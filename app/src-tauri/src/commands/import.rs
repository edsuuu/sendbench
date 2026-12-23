//! Importar em dois passos: mostrar o relatório e só então escolher a pasta.

use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};

use requisita_core::import::{Imported, Report, import_files};
use requisita_core::model::Variables;
use requisita_core::store::write_collection;
use serde::Serialize;
use tauri::{AppHandle, Runtime, State};
use tauri_plugin_dialog::{DialogExt, FilePath};

use crate::commands::collection::{OpenedCollection, pick_folder};
use crate::workspace::Workspace;

/// A última prévia, à espera da pasta. Uma prévia nova descarta a anterior.
#[derive(Default)]
pub struct PendingImport(Mutex<Pending>);

#[derive(Default)]
struct Pending {
    import_id: u64,
    imported: Option<Imported>,
}

impl PendingImport {
    fn lock(&self) -> MutexGuard<'_, Pending> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

#[derive(Debug, Serialize)]
pub struct ImportPreview {
    pub import_id: u64,
    pub report: Report,
}

/// # Errors
/// Arquivo ilegível ou que não é de nenhum formato importado.
pub fn preview(pending: &PendingImport, files: &[PathBuf]) -> Result<ImportPreview, String> {
    let imported = import_files(files).map_err(|error| error.to_string())?;
    let report = imported.report();
    let mut pending = pending.lock();
    pending.import_id += 1;
    pending.imported = Some(imported);
    Ok(ImportPreview {
        import_id: pending.import_id,
        report,
    })
}

/// # Errors
/// Prévia que já passou ou pasta que não está vazia; nesse caso a prévia continua.
pub fn confirm(
    workspace: &Workspace,
    pending: &PendingImport,
    import_id: u64,
    root: &Path,
) -> Result<OpenedCollection, String> {
    let mut pending = pending.lock();
    let imported = pending
        .imported
        .as_ref()
        .filter(|_| pending.import_id == import_id)
        .ok_or("essa importação não vale mais; escolha o arquivo de novo")?;
    write_collection(root, &imported.collection).map_err(|error| error.to_string())?;
    pending.imported = None;
    let opened = workspace.open(root, Variables::new())?;
    workspace.remember(&opened.collection.root);
    Ok(opened)
}

/// Uma coleção e, se quiser, os ambientes dela. `None` quando a pessoa cancela.
#[tauri::command(rename_all = "snake_case")]
pub async fn import_preview<R: Runtime>(
    app: AppHandle<R>,
    pending: State<'_, PendingImport>,
) -> Result<Option<ImportPreview>, String> {
    let Some(files) = app.dialog().file().blocking_pick_files() else {
        return Ok(None);
    };
    let paths: Result<Vec<_>, _> = files.into_iter().map(FilePath::into_path).collect();
    let paths = paths.map_err(|error| error.to_string())?;
    preview(&pending, &paths).map(Some)
}

/// `None` quando a pessoa cancela a escolha da pasta.
#[tauri::command(rename_all = "snake_case")]
pub async fn import_confirm<R: Runtime>(
    app: AppHandle<R>,
    workspace: State<'_, Workspace>,
    pending: State<'_, PendingImport>,
    import_id: u64,
) -> Result<Option<OpenedCollection>, String> {
    let Some(root) = pick_folder(&app)? else {
        return Ok(None);
    };
    confirm(&workspace, &pending, import_id, &root).map(Some)
}
