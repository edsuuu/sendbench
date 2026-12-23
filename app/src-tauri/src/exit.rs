//! Fechar a janela e sair esperam a tela gravar o rascunho.

use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use tauri::menu::{Menu, MenuEvent, MenuItem};
use tauri::{AppHandle, Emitter, Manager, Runtime, State, Window, WindowEvent};

const BEFORE_EXIT: &str = "before-exit";
const SCREEN_TIME: Duration = Duration::from_secs(2);
const QUIT: &str = "quit";

/// Conta os pedidos de saída: só o prazo do mais novo vale.
#[derive(Default)]
pub struct PendingExit(AtomicU64);

/// Avisa a tela e dá a ela dois segundos. Sem resposta, o app sai assim mesmo.
fn ask_screen<R: Runtime>(app: &AppHandle<R>) {
    let request = app.state::<PendingExit>().0.fetch_add(1, Ordering::SeqCst) + 1;
    if let Err(error) = app.emit(BEFORE_EXIT, ()) {
        eprintln!("[ERRO] a tela não recebeu {BEFORE_EXIT}: {error}");
    }
    let app = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(SCREEN_TIME);
        if app.state::<PendingExit>().0.load(Ordering::SeqCst) == request {
            app.exit(0);
        }
    });
}

/// A tela já gravou; pode sair.
#[tauri::command]
pub async fn exit_app<R: Runtime>(app: AppHandle<R>) {
    app.exit(0);
}

/// A gravação falhou: o app fica aberto com o rascunho na tela.
#[tauri::command]
pub async fn cancel_exit(pending: State<'_, PendingExit>) -> Result<(), String> {
    pending.0.fetch_add(1, Ordering::SeqCst);
    Ok(())
}

pub fn on_window_event<R: Runtime>(window: &Window<R>, event: &WindowEvent) {
    if let WindowEvent::CloseRequested { api, .. } = event {
        api.prevent_close();
        ask_screen(window.app_handle());
    }
}

pub fn on_menu_event<R: Runtime>(app: &AppHandle<R>, event: MenuEvent) {
    if event.id() == QUIT {
        ask_screen(app);
    }
}

/// Menu padrão com outro item de sair: o do sistema encerra o processo na hora,
/// sem passar por nenhum evento que dê para segurar.
///
/// # Errors
/// Se o menu não pode ser criado.
pub fn menu<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<Menu<R>> {
    let menu = Menu::default(app)?;
    let items = menu.items()?;
    if let Some(app_menu) = items.first().and_then(|item| item.as_submenu()) {
        let last = app_menu.items()?.len().saturating_sub(1);
        app_menu.remove_at(last)?;
        let label = "Encerrar Requisita";
        let quit = MenuItem::with_id(app, QUIT, label, true, Some("CmdOrCtrl+Q"))?;
        app_menu.append(&quit)?;
    }
    Ok(menu)
}
