//! Loopback-only benchmark adapter. The desktop application is the supported UI.
use faultlab_engine::{Config, Fault, Proxy};
use std::io::{self, BufRead};

#[tokio::main]
async fn main() -> Result<(), String> {
    let upstream = std::env::args()
        .nth(1)
        .ok_or("Pass the local fixture origin")?;
    let proxy = Proxy::start(Config {
        listen: "127.0.0.1:0".into(),
        upstream,
        seed: 42,
        latency_ms: 0,
        jitter_ms: 0,
        fault: Fault::None,
        probability: 0,
        status: 503,
        timeout_ms: 1000,
    })
    .await?;
    println!("{}", proxy.addr.port());
    tokio::task::spawn_blocking(|| io::stdin().lock().lines().next())
        .await
        .map_err(|err| err.to_string())?;
    proxy.stop().await;
    Ok(())
}
