//! Ligar e desligar o mock de uma coleção aberta.

use requisita_core::mock::{MockHit, serve};
use requisita_core::store::load_collection;
use serde::Serialize;
use tauri::{AppHandle, Emitter, Runtime, State};

use crate::workspace::Workspace;

pub const MOCK_HIT: &str = "mock-hit";

/// Um pedido que o mock atendeu.
#[derive(Debug, Clone, Serialize)]
pub struct MockHitEvent {
    collection_id: usize,
    #[serde(flatten)]
    hit: MockHit,
}

impl MockHitEvent {
    pub fn new(collection_id: usize, hit: MockHit) -> Self {
        Self { collection_id, hit }
    }
}

/// Liga com os exemplos como estão no disco agora, no lugar do que já estiver
/// ligado, e devolve a porta. Cada pedido vira um [`MOCK_HIT`].
#[tauri::command(rename_all = "snake_case")]
pub async fn mock_start<R: Runtime>(
    app: AppHandle<R>,
    workspace: State<'_, Workspace>,
    collection_id: usize,
    environment: Option<String>,
    port: u16,
) -> Result<u16, String> {
    let open = workspace.get(collection_id)?;
    if let Some(running) = open.swap_mock(None) {
        running.stop().await;
    }
    let collection = load_collection(&open.root).map_err(|error| error.to_string())?;
    let report = move |hit| {
        let event = MockHitEvent::new(collection_id, hit);
        if let Err(error) = app.emit(MOCK_HIT, event) {
            eprintln!("[ERRO] a tela não recebeu {MOCK_HIT}: {error}");
        }
    };
    let mock = serve(collection, environment, port, report)
        .await
        .map_err(|error| error.to_string())?;
    let port = mock.addr.port();
    open.swap_mock(Some(mock));
    Ok(port)
}

#[tauri::command(rename_all = "snake_case")]
pub async fn mock_stop(
    workspace: State<'_, Workspace>,
    collection_id: usize,
) -> Result<(), String> {
    if let Some(running) = workspace.get(collection_id)?.swap_mock(None) {
        running.stop().await;
    }
    Ok(())
}
