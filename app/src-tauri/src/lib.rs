//! App desktop: comandos IPC finos sobre o `requisita-core`.

pub mod commands;
pub mod exit;
#[cfg(feature = "measure")]
mod measure;
pub mod workspace;

use tauri::{AppHandle, Builder, Manager, RunEvent, Runtime};

use workspace::Workspace;

const RECENTS_FILE: &str = "recentes.json";
const SPOOL_DIR: &str = "respostas";

/// # Errors
/// Se a janela não abre.
pub fn run() -> tauri::Result<()> {
    let builder = with_commands(tauri::Builder::default())
        .plugin(tauri_plugin_dialog::init())
        .on_window_event(exit::on_window_event)
        .setup(|app| {
            let recents = app.path().app_config_dir()?.join(RECENTS_FILE);
            let spool = app.path().app_cache_dir()?.join(SPOOL_DIR);
            let workspace = Workspace::new(recents).with_spool_dir(spool);
            workspace.clear_spool();
            app.manage(workspace);
            Ok(())
        });
    #[cfg(target_os = "macos")]
    let builder = builder.menu(exit::menu).on_menu_event(exit::on_menu_event);
    let context = tauri::generate_context!();
    #[cfg(feature = "measure")]
    let (builder, context) = measure::setup(builder, context);
    builder
        .build(context)?
        .run(|app, event| on_run_event(app, &event));
    Ok(())
}

/// Ao sair, os corpos grandes guardados vão embora.
pub fn on_run_event<R: Runtime>(app: &AppHandle<R>, event: &RunEvent) {
    if matches!(event, RunEvent::Exit)
        && let Some(workspace) = app.try_state::<Workspace>()
    {
        workspace.clear_spool();
    }
}

/// Os comandos que a tela pode chamar. Quem usa registra um [`Workspace`].
pub fn with_commands<R: Runtime>(builder: Builder<R>) -> Builder<R> {
    builder
        .manage(exit::PendingExit::default())
        .manage(commands::import::PendingImport::default())
        .invoke_handler(tauri::generate_handler![
            commands::collection::open_collection,
            commands::collection::create_collection,
            commands::collection::reload_collection,
            commands::collection::recent_collections,
            commands::collection::open_recent,
            commands::collection::create_node,
            commands::collection::write_node,
            commands::collection::move_node,
            commands::collection::delete_node,
            commands::collection::create_environment,
            commands::collection::save_environment,
            commands::request::send_request,
            commands::request::cancel_request,
            commands::request::save_response,
            commands::request::copy_as_curl,
            commands::run::run_collection,
            commands::import::import_preview,
            commands::import::import_confirm,
            commands::mock::mock_start,
            commands::mock::mock_stop,
            exit::exit_app,
            exit::cancel_exit,
            #[cfg(feature = "measure")]
            measure::measure_open,
            #[cfg(feature = "measure")]
            measure::measure_report,
        ])
}
