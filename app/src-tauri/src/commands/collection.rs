//! Abrir e manter coleções. Quem escolhe a pasta é o diálogo do sistema, nunca a tela.

use std::path::PathBuf;

use sendbench_core::model::{Collection, Environment, NodeContent, Variables};
use sendbench_core::store::{self, Reformat, StoreError, Written};
use serde::Serialize;
use tauri::{AppHandle, Runtime, State};
use tauri_plugin_dialog::DialogExt;

use crate::workspace::Workspace;

#[derive(Debug, Serialize)]
pub struct OpenedCollection {
    pub collection_id: usize,
    pub collection: Collection,
}

/// `None` quando a pessoa cancela o diálogo.
pub(crate) fn pick_folder<R: Runtime>(app: &AppHandle<R>) -> Result<Option<PathBuf>, String> {
    let folder = app.dialog().file().blocking_pick_folder();
    let path = folder.map(tauri_plugin_dialog::FilePath::into_path);
    path.transpose().map_err(|error| error.to_string())
}

fn message(error: StoreError) -> String {
    error.to_string()
}

/// `None` quando a pessoa cancela o diálogo.
#[tauri::command(rename_all = "snake_case")]
pub async fn open_collection<R: Runtime>(
    app: AppHandle<R>,
    workspace: State<'_, Workspace>,
) -> Result<Option<OpenedCollection>, String> {
    let Some(root) = pick_folder(&app)? else {
        return Ok(None);
    };
    let opened = workspace.open(&root, Variables::new())?;
    workspace.remember(&opened.collection.root);
    Ok(Some(opened))
}

/// `None` quando a pessoa cancela o diálogo.
#[tauri::command(rename_all = "snake_case")]
pub async fn create_collection<R: Runtime>(
    app: AppHandle<R>,
    workspace: State<'_, Workspace>,
    name: String,
) -> Result<Option<OpenedCollection>, String> {
    let Some(root) = pick_folder(&app)? else {
        return Ok(None);
    };
    store::create_collection(&root, &name).map_err(message)?;
    let opened = workspace.open(&root, Variables::new())?;
    workspace.remember(&opened.collection.root);
    Ok(Some(opened))
}

#[tauri::command(rename_all = "snake_case")]
pub async fn reload_collection(
    workspace: State<'_, Workspace>,
    collection_id: usize,
) -> Result<Collection, String> {
    let open = workspace.get(collection_id)?;
    store::load_collection(&open.root).map_err(message)
}

/// Pastas abertas antes, da mais nova para a mais velha.
#[tauri::command(rename_all = "snake_case")]
pub async fn recent_collections(workspace: State<'_, Workspace>) -> Result<Vec<String>, String> {
    Ok(workspace.recents())
}

/// Único comando que recebe caminho absoluto, e só um que está na lista de recentes.
#[tauri::command(rename_all = "snake_case")]
pub async fn open_recent(
    workspace: State<'_, Workspace>,
    path: String,
) -> Result<OpenedCollection, String> {
    if !workspace.recents().contains(&path) {
        return Err("a pasta não está na lista de recentes".to_owned());
    }
    let opened = workspace.open(path.as_ref(), Variables::new())?;
    workspace.remember(&opened.collection.root);
    Ok(opened)
}

/// Devolve o caminho do que foi criado.
#[tauri::command(rename_all = "snake_case")]
pub async fn create_node(
    workspace: State<'_, Workspace>,
    collection_id: usize,
    parent: String,
    node: NodeContent,
) -> Result<String, String> {
    let open = workspace.get(collection_id)?;
    store::create_node(&open.root, &parent, &node).map_err(message)
}

#[tauri::command(rename_all = "snake_case")]
pub async fn write_node(
    workspace: State<'_, Workspace>,
    collection_id: usize,
    rel_path: String,
    node: NodeContent,
    reformat: Reformat,
) -> Result<Written, String> {
    let open = workspace.get(collection_id)?;
    store::write_node(&open.root, &rel_path, &node, reformat).map_err(message)
}

#[tauri::command(rename_all = "snake_case")]
pub async fn move_node(
    workspace: State<'_, Workspace>,
    collection_id: usize,
    from: String,
    to: String,
    seq: u32,
) -> Result<(), String> {
    let open = workspace.get(collection_id)?;
    store::move_node(&open.root, &from, &to, seq).map_err(message)
}

#[tauri::command(rename_all = "snake_case")]
pub async fn delete_node(
    workspace: State<'_, Workspace>,
    collection_id: usize,
    rel_path: String,
) -> Result<(), String> {
    let open = workspace.get(collection_id)?;
    store::delete_node(&open.root, &rel_path).map_err(message)
}

/// Devolve o nome do ambiente criado, que pode ganhar sufixo.
#[tauri::command(rename_all = "snake_case")]
pub async fn create_environment(
    workspace: State<'_, Workspace>,
    collection_id: usize,
    name: String,
) -> Result<String, String> {
    let open = workspace.get(collection_id)?;
    store::create_environment(&open.root, &name).map_err(message)
}

#[tauri::command(rename_all = "snake_case")]
pub async fn save_environment(
    workspace: State<'_, Workspace>,
    collection_id: usize,
    environment: Environment,
    reformat: Reformat,
) -> Result<Written, String> {
    let open = workspace.get(collection_id)?;
    store::save_environment(&open.root, &environment, reformat).map_err(message)
}
