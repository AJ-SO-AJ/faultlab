#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use faultlab_engine::{Config, Proxy, Snapshot};
use tokio::sync::Mutex;

#[derive(Default)]
struct Lab(Mutex<(Option<Proxy>, Snapshot)>);

#[tauri::command]
async fn start_proxy(config: Config, lab: tauri::State<'_, Lab>) -> Result<String, String> {
    let mut state = lab.0.lock().await;
    if state.0.is_some() {
        return Err("Stop the running proxy before starting another".into());
    }
    let proxy = Proxy::start(config).await?;
    let address = proxy.addr.to_string();
    *state = (Some(proxy), Snapshot::default());
    Ok(address)
}

#[tauri::command]
async fn stop_proxy(lab: tauri::State<'_, Lab>) -> Result<(), String> {
    let mut state = lab.0.lock().await;
    if let Some(proxy) = state.0.take() {
        state.1 = proxy.stop().await;
    }
    Ok(())
}

#[tauri::command]
async fn read_inspector(lab: tauri::State<'_, Lab>) -> Result<Snapshot, String> {
    let state = lab.0.lock().await;
    Ok(state
        .0
        .as_ref()
        .map(Proxy::snapshot)
        .unwrap_or_else(|| state.1.clone()))
}

fn main() {
    tauri::Builder::default()
        .manage(Lab::default())
        .invoke_handler(tauri::generate_handler![
            start_proxy,
            stop_proxy,
            read_inspector
        ])
        .run(tauri::generate_context!())
        .expect("FaultLab desktop runtime could not start");
}
