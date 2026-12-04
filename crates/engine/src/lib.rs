use std::{
    collections::VecDeque,
    io,
    net::SocketAddr,
    sync::{
        atomic::{AtomicU64, Ordering},
        Arc, Mutex,
    },
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use bytes::Bytes;
use http_body_util::{BodyExt, Full, Limited};
use hyper::{
    body::{Body, Incoming},
    header::{self, HeaderMap},
    service::service_fn,
    Method, Request, Response, StatusCode, Uri, Version,
};
use hyper_util::rt::{TokioIo, TokioTimer};
use serde::{Deserialize, Serialize};
use tokio::{
    net::{TcpListener, TcpStream},
    sync::watch,
    task::{JoinHandle, JoinSet},
    time::{sleep, timeout},
};

const MAX_CONNECTIONS: usize = 32;
const MAX_BODY: usize = 2 * 1024 * 1024;
const HISTORY: usize = 300;
const SHUTDOWN: Duration = Duration::from_secs(2);

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Fault {
    #[default]
    None,
    HttpError,
    Timeout,
    Disconnect,
    Malformed,
}

#[derive(Clone, Deserialize)]
pub struct Config {
    pub listen: String,
    pub upstream: String,
    pub seed: u32,
    pub latency_ms: u32,
    pub jitter_ms: u32,
    pub fault: Fault,
    pub probability: u8,
    pub status: u16,
    pub timeout_ms: u32,
}

impl Config {
    fn validate(&self) -> Result<(SocketAddr, hyper::http::uri::Authority), String> {
        let listen: SocketAddr = self
            .listen
            .parse()
            .map_err(|_| "Enter a numeric listening address and port")?;
        if !listen.ip().is_loopback() {
            return Err("The listening address must be loopback".into());
        }
        let uri: Uri = self.upstream.parse().map_err(|_| "Enter an HTTP origin")?;
        let authority = uri
            .authority()
            .filter(|value| !value.as_str().contains('@'));
        if uri.scheme_str() != Some("http") || uri.path() != "/" || uri.query().is_some() {
            return Err("Use an HTTP origin such as http://127.0.0.1:8000".into());
        }
        let authority = authority.ok_or("The upstream needs a host")?;
        if !matches!(self.status, 400..=599)
            || self.probability > 100
            || self.latency_ms > 30_000
            || self.jitter_ms > 30_000
            || !(1..=60_000).contains(&self.timeout_ms)
        {
            return Err("Check fault settings against their allowed ranges".into());
        }
        Ok((listen, authority.clone()))
    }

    fn decision(&self, id: u64) -> (Duration, Fault) {
        let seed = u64::from(self.seed) ^ id.rotate_left(32);
        let jitter = mix(seed) % (u64::from(self.jitter_ms) + 1);
        let applied = mix(seed ^ 0xd1b54a32d192ed03) % 100 < u64::from(self.probability);
        (
            Duration::from_millis(u64::from(self.latency_ms) + jitter),
            if applied { self.fault } else { Fault::None },
        )
    }
}

// SplitMix64 finalizer with fixed constants for repeatable scenarios.
fn mix(mut value: u64) -> u64 {
    value = (value ^ (value >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
    value = (value ^ (value >> 27)).wrapping_mul(0x94d049bb133111eb);
    value ^ (value >> 31)
}

#[derive(Clone, Serialize)]
pub struct Entry {
    id: u64,
    method: String,
    path: String,
    status: Option<u16>,
    duration_ms: u64,
    timestamp_ms: u64,
    delay_ms: u64,
    fault: Fault,
    outcome: &'static str,
    request_headers: Vec<(String, String)>,
    response_headers: Vec<(String, String)>,
}

#[derive(Clone, Default, Serialize)]
pub struct Snapshot {
    success: u64,
    failure: u64,
    entries: VecDeque<Entry>,
}

struct Session {
    config: Config,
    upstream: hyper::http::uri::Authority,
    upstream_addresses: Vec<SocketAddr>,
    sequence: AtomicU64,
    history: Mutex<Snapshot>,
}

pub struct Proxy {
    pub addr: SocketAddr,
    session: Arc<Session>,
    stop: watch::Sender<bool>,
    task: Option<JoinHandle<()>>,
}

impl Proxy {
    pub async fn start(config: Config) -> Result<Self, String> {
        let (listen, upstream) = config.validate()?;
        let listener = TcpListener::bind(listen)
            .await
            .map_err(|err| format!("Cannot bind {listen}: {err}"))?;
        let addr = listener.local_addr().map_err(|err| err.to_string())?;
        let upstream_port = upstream.port_u16().unwrap_or(80);
        let host = upstream.host().trim_matches(['[', ']']);
        let addresses = timeout(
            Duration::from_secs(3),
            tokio::net::lookup_host((host, upstream_port)),
        )
        .await
        .map_err(|_| "Upstream DNS lookup timed out")?
        .map_err(|err| format!("Upstream DNS lookup failed: {err}"))?;
        let upstream_addresses: Vec<_> = addresses.collect();
        if upstream_addresses.is_empty() {
            return Err("Upstream DNS lookup returned no addresses".into());
        }
        if upstream_addresses.iter().any(|target| {
            target.port() == addr.port() && target.ip().to_canonical() == addr.ip().to_canonical()
        }) {
            return Err("The upstream points to the proxy itself".into());
        }
        let session = Arc::new(Session {
            config,
            upstream,
            upstream_addresses,
            sequence: 0.into(),
            history: Mutex::default(),
        });
        let (stop, shutdown) = watch::channel(false);
        let task = tokio::spawn(serve(listener, session.clone(), shutdown));
        Ok(Self {
            addr,
            session,
            stop,
            task: Some(task),
        })
    }

    pub fn snapshot(&self) -> Snapshot {
        self.session.history.lock().unwrap().clone()
    }

    pub async fn stop(mut self) -> Snapshot {
        let _ = self.stop.send(true);
        if let Some(task) = self.task.take() {
            let _ = task.await;
        }
        self.snapshot()
    }
}

impl Drop for Proxy {
    fn drop(&mut self) {
        let _ = self.stop.send(true);
    }
}

async fn serve(listener: TcpListener, session: Arc<Session>, mut shutdown: watch::Receiver<bool>) {
    let mut connections = JoinSet::new();
    loop {
        tokio::select! {
            biased;
            _ = shutdown.changed() => break,
            _ = connections.join_next(), if !connections.is_empty() => {},
            accepted = listener.accept(), if connections.len() < MAX_CONNECTIONS => {
                match accepted {
                    Ok((stream, _)) => {
                        connections.spawn(connection(stream, session.clone(), shutdown.clone()));
                    }
                    Err(_) => sleep(Duration::from_millis(100)).await,
                }
            }
        }
    }
    drop(listener);
    if timeout(SHUTDOWN, async {
        while connections.join_next().await.is_some() {}
    })
    .await
    .is_err()
    {
        connections.shutdown().await;
    }
}

async fn connection(stream: TcpStream, session: Arc<Session>, mut shutdown: watch::Receiver<bool>) {
    let conn = hyper::server::conn::http1::Builder::new()
        .timer(TokioTimer::new())
        .header_read_timeout(Duration::from_secs(10))
        .max_buf_size(32 * 1024)
        .serve_connection(
            TokioIo::new(stream),
            service_fn(move |req| handle(req, session.clone())),
        );
    tokio::pin!(conn);
    tokio::select! {
        _ = &mut conn => {},
        _ = sleep(Duration::from_secs(150)) => {},
        _ = shutdown.changed() => {
            conn.as_mut().graceful_shutdown();
            let _ = conn.await;
        }
    }
}

type Reply = Response<Full<Bytes>>;

fn reply(status: StatusCode, text: &'static str) -> Reply {
    let mut response = Response::new(Full::new(Bytes::from_static(text.as_bytes())));
    *response.status_mut() = status;
    response.headers_mut().insert(
        header::CONTENT_TYPE,
        header::HeaderValue::from_static("text/plain; charset=utf-8"),
    );
    response
}

fn strip_hop(headers: &mut HeaderMap) {
    let named: Vec<_> = headers
        .get_all(header::CONNECTION)
        .iter()
        .flat_map(|value| value.as_bytes().split(|byte| *byte == b','))
        .filter_map(|value| std::str::from_utf8(value).ok())
        .filter_map(|value| header::HeaderName::from_bytes(value.trim().as_bytes()).ok())
        .collect();
    for name in named {
        headers.remove(name);
    }
    for name in [
        "connection",
        "keep-alive",
        "proxy-connection",
        "proxy-authenticate",
        "proxy-authorization",
        "te",
        "trailer",
        "transfer-encoding",
        "upgrade",
    ] {
        headers.remove(name);
    }
}

// An allowlist also masks custom credential headers. Header values are bounded.
fn inspect(headers: &HeaderMap) -> Vec<(String, String)> {
    headers
        .iter()
        .take(24)
        .map(|(name, value)| {
            let visible = matches!(name.as_str(), "content-type" | "content-length" | "accept");
            let value = if visible {
                value
                    .to_str()
                    .unwrap_or("[binary]")
                    .chars()
                    .take(96)
                    .collect()
            } else {
                "[masked]".into()
            };
            (name.as_str().chars().take(96).collect(), value)
        })
        .collect()
}

async fn handle(req: Request<Incoming>, session: Arc<Session>) -> Result<Reply, io::Error> {
    let id = session.sequence.fetch_add(1, Ordering::Relaxed) + 1;
    let start = Instant::now();
    let timestamp_ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64;
    let method = req.method().clone();
    let path = req.uri().path().chars().take(512).collect();
    let request_headers = inspect(req.headers());
    let (delay, mut fault) = session.config.decision(id);
    let mut delay_ms = delay.as_millis() as u64;
    let (mut response, outcome) = if method == Method::CONNECT
        || req.headers().contains_key(header::UPGRADE)
        || req.uri().scheme().is_some()
        || req
            .uri()
            .path_and_query()
            .is_none_or(|path| !path.as_str().starts_with('/'))
    {
        fault = Fault::None;
        delay_ms = 0;
        (
            Some(reply(
                StatusCode::BAD_REQUEST,
                "FaultLab accepts origin-form HTTP requests only",
            )),
            "proxy_error",
        )
    } else {
        sleep(delay).await;
        match fault {
            Fault::HttpError => (
                Some(reply(
                    StatusCode::from_u16(session.config.status).unwrap(),
                    "FaultLab injected an HTTP error",
                )),
                "injected",
            ),
            Fault::Timeout => {
                sleep(Duration::from_millis(u64::from(session.config.timeout_ms))).await;
                (
                    Some(reply(
                        StatusCode::GATEWAY_TIMEOUT,
                        "FaultLab injected a timeout",
                    )),
                    "injected",
                )
            }
            Fault::Disconnect => (None, "injected"),
            Fault::Malformed => {
                let mut response = reply(StatusCode::OK, "{\"faultlab\":");
                response.headers_mut().insert(
                    header::CONTENT_TYPE,
                    header::HeaderValue::from_static("application/json"),
                );
                (Some(response), "injected")
            }
            Fault::None => match forward(req, &session).await {
                Ok(response) => {
                    let outcome = if response.status().is_client_error()
                        || response.status().is_server_error()
                    {
                        "upstream_status"
                    } else {
                        "success"
                    };
                    (Some(response), outcome)
                }
                Err((status, message, category)) => (Some(reply(status, message)), category),
            },
        }
    };
    if let Some(response) = &mut response {
        if method == Method::HEAD && outcome == "injected" {
            *response.body_mut() = Full::new(Bytes::new());
        }
        if outcome == "injected" || outcome == "proxy_error" {
            response.headers_mut().insert(
                header::CONNECTION,
                header::HeaderValue::from_static("close"),
            );
        }
    }
    let entry = Entry {
        id,
        method: method.to_string(),
        path,
        status: response.as_ref().map(|response| response.status().as_u16()),
        duration_ms: start.elapsed().as_millis() as u64,
        timestamp_ms,
        delay_ms,
        fault,
        outcome,
        request_headers,
        response_headers: response
            .as_ref()
            .map(|response| inspect(response.headers()))
            .unwrap_or_default(),
    };
    let mut history = session.history.lock().unwrap();
    if outcome == "success" {
        history.success += 1;
    } else {
        history.failure += 1;
    }
    history.entries.push_front(entry);
    history.entries.truncate(HISTORY);
    response.ok_or_else(|| io::Error::new(io::ErrorKind::ConnectionAborted, "Injected disconnect"))
}

type Failure = (StatusCode, &'static str, &'static str);

async fn forward(req: Request<Incoming>, session: &Session) -> Result<Reply, Failure> {
    let (mut parts, body) = req.into_parts();
    if body.size_hint().lower() > MAX_BODY as u64 {
        return Err((
            StatusCode::PAYLOAD_TOO_LARGE,
            "Request body exceeds 2 MiB",
            "proxy_error",
        ));
    }

    let body = timeout(
        Duration::from_secs(15),
        Limited::new(body, MAX_BODY).collect(),
    )
    .await
    .map_err(|_| {
        (
            StatusCode::REQUEST_TIMEOUT,
            "Request body timed out",
            "proxy_error",
        )
    })?
    .map_err(|err| {
        if err.is::<http_body_util::LengthLimitError>() {
            (
                StatusCode::PAYLOAD_TOO_LARGE,
                "Request body exceeds 2 MiB",
                "proxy_error",
            )
        } else {
            (
                StatusCode::BAD_REQUEST,
                "Request body could not be read",
                "proxy_error",
            )
        }
    })?;
    let body = body.to_bytes();
    let path = parts
        .uri
        .path_and_query()
        .expect("validated origin form")
        .clone();
    parts.uri = Uri::builder()
        .path_and_query(path)
        .build()
        .expect("validated path");
    parts.version = Version::HTTP_11;
    strip_hop(&mut parts.headers);
    parts.headers.remove(header::CONTENT_LENGTH);
    parts.headers.insert(
        header::HOST,
        header::HeaderValue::from_str(session.upstream.as_str()).expect("valid authority"),
    );
    parts.headers.insert(
        header::CONNECTION,
        header::HeaderValue::from_static("close"),
    );
    let request = Request::from_parts(parts, Full::new(body));
    timeout(Duration::from_secs(20), async {
        let stream = TcpStream::connect(session.upstream_addresses.as_slice())
            .await
            .map_err(|_| {
                (
                    StatusCode::BAD_GATEWAY,
                    "Could not connect to upstream",
                    "upstream_error",
                )
            })?;
        let (mut sender, connection) = hyper::client::conn::http1::handshake(TokioIo::new(stream))
            .await
            .map_err(|_| {
                (
                    StatusCode::BAD_GATEWAY,
                    "Upstream handshake failed",
                    "upstream_error",
                )
            })?;
        let exchange = async {
            let response = sender.send_request(request).await.map_err(|_| {
                (
                    StatusCode::BAD_GATEWAY,
                    "Upstream response failed",
                    "upstream_error",
                )
            })?;
            let (mut parts, body) = response.into_parts();
            if parts.status.is_informational() {
                return Err((
                    StatusCode::BAD_GATEWAY,
                    "Upstream protocol upgrade is unsupported",
                    "upstream_error",
                ));
            }
            strip_hop(&mut parts.headers);
            let body = Limited::new(body, MAX_BODY).collect().await.map_err(|_| {
                (
                    StatusCode::BAD_GATEWAY,
                    "Upstream response was incomplete or exceeded 2 MiB",
                    "upstream_error",
                )
            })?;
            parts.version = Version::HTTP_11;
            Ok(Response::from_parts(parts, Full::new(body.to_bytes())))
        };
        tokio::pin!(exchange);
        tokio::select! {
            result = &mut exchange => result,
            _ = connection => exchange.await,
        }
    })
    .await
    .map_err(|_| {
        (
            StatusCode::GATEWAY_TIMEOUT,
            "Upstream response timed out",
            "upstream_error",
        )
    })?
}

#[cfg(test)]
mod tests;
