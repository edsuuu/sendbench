//! Enviar uma request, cancelar, salvar a resposta e copiar como cURL.

use std::path::PathBuf;

use requisita_core::curl::to_curl;
use requisita_core::execute::{execute_request, resolve_request, send_options};
use requisita_core::http::{HttpError, with_checked_files};
use requisita_core::model::Execution;
use serde::Serialize;
use tauri::{AppHandle, Runtime, State};
use tauri_plugin_dialog::DialogExt;

use crate::workspace::{CANCELLED, Workspace};

/// Relê a coleção antes de enviar: vale o que está no disco, não a cópia da tela.
#[tauri::command(rename_all = "snake_case")]
pub async fn send_request(
    workspace: State<'_, Workspace>,
    collection_id: usize,
    rel_path: String,
    environment: Option<String>,
    allowed_files: Vec<PathBuf>,
) -> Result<Execution, String> {
    let open = workspace.get(collection_id)?;
    let (turn, cancelled) = open.start_send();
    let sending = async {
        let (collection, mut session) = open.load().await?;
        session.environment = environment;
        session.allowed_files = allowed_files;
        session.spool_dir = workspace.spool_dir();
        Ok::<_, String>(execute_request(&collection, &rel_path, &mut session).await)
    };
    tokio::select! {
        execution = sending => open.finish_send(turn, execution?),
        _ = cancelled => Err(CANCELLED.to_owned()),
    }
}

#[tauri::command(rename_all = "snake_case")]
pub async fn cancel_request(
    workspace: State<'_, Workspace>,
    collection_id: usize,
) -> Result<(), String> {
    workspace.get(collection_id)?.cancel_send();
    Ok(())
}

/// Grava o corpo inteiro da última resposta, sem reenviar. `false` quando a
/// pessoa cancela o diálogo.
#[tauri::command(rename_all = "snake_case")]
pub async fn save_response<R: Runtime>(
    app: AppHandle<R>,
    workspace: State<'_, Workspace>,
    collection_id: usize,
) -> Result<bool, String> {
    let response = workspace.get(collection_id)?.savable()?;
    let Some(file) = app.dialog().file().blocking_save_file() else {
        return Ok(false);
    };
    let destination = file.into_path().map_err(|error| error.to_string())?;
    response.write_to(&destination)?;
    Ok(true)
}

/// Em JSON: `{"command": "curl ..."}` ou `{"external_file": "/..."}`.
#[derive(Debug, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum CurlCopy {
    Command(String),
    /// A tela confirma e pede de novo com ele em `allowed_files`.
    ExternalFile(PathBuf),
}

/// ponytail: espera o envio em curso soltar a sessão; copiar de uma fotografia
/// dela se isso incomodar.
#[tauri::command(rename_all = "snake_case")]
pub async fn copy_as_curl(
    workspace: State<'_, Workspace>,
    collection_id: usize,
    rel_path: String,
    environment: Option<String>,
    allowed_files: Vec<PathBuf>,
) -> Result<CurlCopy, String> {
    let open = workspace.get(collection_id)?;
    let (collection, mut session) = open.load().await?;
    session.environment = environment;
    session.allowed_files = allowed_files;
    let request =
        resolve_request(&collection, &rel_path, &session).map_err(|error| error.to_string())?;
    match with_checked_files(&request, &send_options(&collection, &session)) {
        Ok(request) => to_curl(&request)
            .map(CurlCopy::Command)
            .map_err(|error| error.to_string()),
        Err(HttpError::ExternalFile { path }) => Ok(CurlCopy::ExternalFile(path)),
        Err(error) => Err(error.to_string()),
    }
}
