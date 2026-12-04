use super::*;

fn config() -> Config {
    Config {
        listen: "127.0.0.1:0".into(),
        upstream: "http://127.0.0.1:1".into(),
        seed: 42,
        latency_ms: 0,
        jitter_ms: 0,
        fault: Fault::None,
        probability: 100,
        status: 503,
        timeout_ms: 10,
    }
}

#[test]
fn validates_and_repeats_faults() {
    let mut config = config();
    config.fault = Fault::HttpError;
    config.probability = 35;
    config.jitter_ms = 17;
    let decisions: Vec<_> = (1..=100).map(|id| config.decision(id)).collect();
    assert_eq!(
        decisions,
        (1..=100).map(|id| config.decision(id)).collect::<Vec<_>>()
    );
    assert!(decisions
        .iter()
        .any(|(_, fault)| *fault == Fault::HttpError));
    assert!(decisions.iter().any(|(_, fault)| *fault == Fault::None));
    assert!(decisions.iter().all(|(delay, _)| delay.as_millis() <= 17));
    config.listen = "0.0.0.0:0".into();
    assert!(config.validate().is_err());
}

async fn request(addr: SocketAddr, wire: String) -> String {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let mut stream = TcpStream::connect(addr).await.unwrap();
    stream.write_all(wire.as_bytes()).await.unwrap();
    let mut response = String::new();
    timeout(Duration::from_secs(3), stream.read_to_string(&mut response))
        .await
        .unwrap()
        .unwrap();
    response
}

fn get() -> String {
    "GET /test?token=secret HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\nAuthorization: Bearer secret\r\n\r\n".into()
}

#[tokio::test]
async fn injects_all_terminal_faults_and_releases_listener() {
    for (fault, prefix) in [
        (Fault::HttpError, "HTTP/1.1 503"),
        (Fault::Timeout, "HTTP/1.1 504"),
        (Fault::Disconnect, ""),
        (Fault::Malformed, "HTTP/1.1 200"),
    ] {
        let proxy = Proxy::start(Config { fault, ..config() }).await.unwrap();
        let addr = proxy.addr;
        let response = request(addr, get()).await;
        if prefix.is_empty() {
            assert!(response.is_empty());
        } else {
            assert!(response.starts_with(prefix), "{response}");
        }
        if fault == Fault::Malformed {
            assert!(response.ends_with("{\"faultlab\":"));
        }
        let snapshot = proxy.snapshot();
        assert_eq!(snapshot.failure, 1);
        let entry = &snapshot.entries[0];
        assert_eq!(entry.path, "/test");
        assert_eq!(entry.fault, fault);
        assert!(entry
            .request_headers
            .contains(&("authorization".into(), "[masked]".into())));
        proxy.stop().await;
        assert!(TcpStream::connect(addr).await.is_err());
    }
}

#[tokio::test]
async fn forwards_concurrent_posts_and_rejects_large_body() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let upstream = listener.local_addr().unwrap();
    let server = tokio::spawn(async move {
        let mut connections = JoinSet::new();
        for _ in 0..8 {
            let (stream, _) = listener.accept().await.unwrap();
            connections.spawn(async move {
                let service = service_fn(|req: Request<Incoming>| async move {
                    assert_eq!(req.method(), Method::POST);
                    assert_eq!(req.uri(), "/test?q=one");
                    assert_eq!(req.headers()[header::HOST], upstream.to_string());
                    assert!(!req.headers().contains_key("x-hop"));
                    let data = req.into_body().collect().await.unwrap().to_bytes();
                    Ok::<_, std::convert::Infallible>(Response::new(Full::new(data)))
                });
                hyper::server::conn::http1::Builder::new()
                    .serve_connection(TokioIo::new(stream), service)
                    .await
                    .unwrap();
            });
        }
        while let Some(result) = connections.join_next().await {
            result.unwrap();
        }
    });
    let proxy = Proxy::start(Config {
        upstream: format!("http://{upstream}"),
        ..config()
    })
    .await
    .unwrap();
    let addr = proxy.addr;
    let mut clients = JoinSet::new();
    for _ in 0..8 {
        clients.spawn(request(addr, "POST /test?q=one HTTP/1.1\r\nHost: localhost\r\nConnection: close, x-hop\r\nX-Hop: remove\r\nContent-Length: 4\r\n\r\ndata".into()));
    }
    while let Some(result) = clients.join_next().await {
        let response = result.unwrap();
        assert!(response.starts_with("HTTP/1.1 200"), "{response}");
        assert!(response.ends_with("data"));
    }
    server.await.unwrap();
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let mut stream = TcpStream::connect(addr).await.unwrap();
    stream.write_all(format!("POST / HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\nContent-Length: {}\r\n\r\n", MAX_BODY + 1).as_bytes()).await.unwrap();
    let mut response = String::new();
    timeout(Duration::from_secs(2), stream.read_to_string(&mut response))
        .await
        .unwrap()
        .unwrap();
    assert!(response.starts_with("HTTP/1.1 413"), "{response}");
    assert_eq!(proxy.snapshot().success, 8);
    proxy.stop().await;
}
#[tokio::test]
async fn reports_upstream_connection_failure() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let upstream = listener.local_addr().unwrap();
    let proxy = Proxy::start(Config {
        upstream: format!("http://{upstream}"),
        ..config()
    })
    .await
    .unwrap();
    drop(listener);
    let response = request(proxy.addr, get()).await;
    assert!(response.starts_with("HTTP/1.1 502"), "{response}");
    assert!(response.ends_with("Could not connect to upstream"));
    let record = proxy.stop().await;
    assert_eq!(record.entries[0].outcome, "upstream_error");
}

#[tokio::test]
async fn shutdown_drains_an_in_flight_request() {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let proxy = Proxy::start(Config {
        fault: Fault::HttpError,
        latency_ms: 80,
        ..config()
    })
    .await
    .unwrap();
    let mut stream = TcpStream::connect(proxy.addr).await.unwrap();
    stream.write_all(get().as_bytes()).await.unwrap();
    timeout(Duration::from_secs(2), async {
        while proxy.session.sequence.load(Ordering::Relaxed) == 0 {
            tokio::task::yield_now().await;
        }
    })
    .await
    .unwrap();
    let stop = tokio::spawn(proxy.stop());
    let mut response = String::new();
    timeout(Duration::from_secs(2), stream.read_to_string(&mut response))
        .await
        .unwrap()
        .unwrap();
    assert!(response.starts_with("HTTP/1.1 503"), "{response}");
    let record = stop.await.unwrap();
    assert_eq!(record.entries[0].delay_ms, 80);
    assert!(record.entries[0].duration_ms >= 80);
}
