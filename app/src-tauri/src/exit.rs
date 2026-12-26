//! Fechar a janela e sair esperam a tela gravar o rascunho.

use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use tauri::menu::{
    AboutMetadata, HELP_SUBMENU_ID, Menu, MenuEvent, MenuItem, SubmenuBuilder, WINDOW_SUBMENU_ID,
};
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

/// Menu do macOS em português. O padrão do Tauri vem em inglês, e o item de sair
/// dele encerra o processo na hora, sem passar por nenhum evento que dê para segurar.
///
/// # Errors
/// Se o menu não pode ser criado.
pub fn menu<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<Menu<R>> {
    let about = AboutMetadata {
        name: Some("sendbench".to_owned()),
        version: Some(app.package_info().version.to_string()),
        ..AboutMetadata::default()
    };
    let app_menu = SubmenuBuilder::new(app, "sendbench")
        .about_with_text("Sobre o sendbench", Some(about))
        .separator()
        .services_with_text("Serviços")
        .separator()
        .hide_with_text("Ocultar sendbench")
        .hide_others_with_text("Ocultar Outros")
        .separator()
        .item(&MenuItem::with_id(
            app,
            QUIT,
            "Encerrar sendbench",
            true,
            Some("CmdOrCtrl+Q"),
        )?)
        .build()?;
    let file = SubmenuBuilder::new(app, "Arquivo")
        .close_window_with_text("Fechar Janela")
        .build()?;
    let edit = SubmenuBuilder::new(app, "Editar")
        .undo_with_text("Desfazer")
        .redo_with_text("Refazer")
        .separator()
        .cut_with_text("Cortar")
        .copy_with_text("Copiar")
        .paste_with_text("Colar")
        .select_all_with_text("Selecionar Tudo")
        .build()?;
    let view = SubmenuBuilder::new(app, "Visualizar")
        .fullscreen_with_text("Entrar em Tela Cheia")
        .build()?;
    let window = SubmenuBuilder::with_id(app, WINDOW_SUBMENU_ID, "Janela")
        .minimize_with_text("Minimizar")
        .maximize_with_text("Zoom")
        .separator()
        .close_window_with_text("Fechar Janela")
        .build()?;
    let help = SubmenuBuilder::with_id(app, HELP_SUBMENU_ID, "Ajuda").build()?;
    Menu::with_items(app, &[&app_menu, &file, &edit, &view, &window, &help])
}
