//! Importar e ligar o mock como a tela faz. O diálogo do sistema não existe em
//! teste, então a importação é chamada pelas funções que vêm depois dele.

use std::fs;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::sync::mpsc::channel;
use std::time::Duration;

use requisita_app_lib::commands::import::{PendingImport, confirm, preview};
use requisita_app_lib::commands::mock::MOCK_HIT;
use requisita_app_lib::with_commands;
use requisita_app_lib::workspace::Workspace;
use requisita_core::model::Variables;
use requisita_core::store::create_collection;
use requisita_core::test_support::{listener, temp_dir};
use serde_json::{Value, json};
use tauri::ipc::{CallbackFn, InvokeBody};
use tauri::test::{INVOKE_KEY, MockRuntime, get_ipc_response, mock_builder};
use tauri::test::{mock_context, noop_assets};
use tauri::webview::InvokeRequest;
use tauri::{App, Listener, Manager, WebviewWindow, WebviewWindowBuilder};
use tokio::sync::oneshot::error::TryRecvError;

const COLLECTION: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../crates/core/tests/fixtures/postman-collection.json"
);
const DEMO: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../examples/demo");

struct Screen {
    app: App<MockRuntime>,
    window: WebviewWindow<MockRuntime>,
}

impl Screen {
    fn new(folder: &Path) -> Self {
        let app = with_commands(mock_builder())
            .manage(Workspace::new(folder.join("recentes.json")))
            .build(mock_context(noop_assets()))
            .unwrap();
        let window = WebviewWindowBuilder::new(&app, "main", Default::default())
            .build()
            .unwrap();
        Self { app, window }
    }

    fn invoke(&self, command: &str, arguments: Value) -> Result<Value, Value> {
        let url = if cfg!(windows) {
            "http://tauri.localhost"
        } else {
            "tauri://localhost"
        };
        let request = InvokeRequest {
            cmd: command.to_owned(),
            callback: CallbackFn(0),
            error: CallbackFn(1),
            url: url.parse().unwrap(),
            body: InvokeBody::Json(arguments),
            headers: Default::default(),
            invoke_key: INVOKE_KEY.to_owned(),
        };
        get_ipc_response(&self.window, request).map(|body| body.deserialize().unwrap())
    }

    fn open(&self, root: &str) -> usize {
        let workspace = self.app.state::<Workspace>();
        let opened = workspace.open(root.as_ref(), Variables::new()).unwrap();
        opened.collection_id
    }

    /// A porta sai da faixa de teste; se outro teste a pegar antes, tenta outra.
    fn start_mock(&self, collection_id: usize) -> u16 {
        loop {
            let port = listener().local_addr().unwrap().port();
            let arguments = json!({
                "collection_id": collection_id, "environment": "local", "port": port
            });
            match self.invoke("mock_start", arguments) {
                Err(error) if error == json!(format!("porta {port} em uso")) => continue,
                result => return serde_json::from_value(result.unwrap()).unwrap(),
            }
        }
    }
}

fn get(port: u16, path: &str) -> std::io::Result<String> {
    let mut stream = TcpStream::connect(("127.0.0.1", port))?;
    stream.set_read_timeout(Some(Duration::from_secs(5)))?;
    write!(
        stream,
        "GET {path} HTTP/1.1\r\nHost: a\r\nConnection: close\r\n\r\n"
    )?;
    let mut response = String::new();
    stream.read_to_string(&mut response)?;
    Ok(response)
}

/// O desligamento é pedido; o servidor fecha a porta logo depois.
fn is_closed(port: u16) -> bool {
    (0..100).any(|_| {
        std::thread::sleep(Duration::from_millis(20));
        TcpStream::connect(("127.0.0.1", port)).is_err()
    })
}

fn entries(folder: &Path) -> Vec<PathBuf> {
    let entries = fs::read_dir(folder).unwrap();
    entries.map(|entry| entry.unwrap().path()).collect()
}

#[test]
fn import_confirm_refuses_non_empty_dir() {
    let folder = temp_dir();
    let screen = Screen::new(folder.path());
    let workspace = screen.app.state::<Workspace>();
    let pending = screen.app.state::<PendingImport>();
    let busy = folder.path().join("ocupada");
    fs::create_dir(&busy).unwrap();
    fs::write(busy.join("leia.txt"), "não mexa").unwrap();
    let shown = preview(&pending, &[COLLECTION.into()]).unwrap();
    assert_eq!(shown.report.requests, 6);

    let refused = confirm(&workspace, &pending, shown.import_id, &busy);

    assert_eq!(
        refused.unwrap_err(),
        "a pasta de destino precisa estar vazia"
    );
    assert_eq!(entries(&busy), [busy.join("leia.txt")]);
    // A prévia continua valendo: é só escolher outra pasta.
    let empty = folder.path().join("nova");
    let opened = confirm(&workspace, &pending, shown.import_id, &empty).unwrap();
    assert_eq!(opened.collection.manifest.name, "Loja de exemplo");
    assert_eq!(workspace.recents().len(), 1);
    // Confirmada, ela acaba.
    let again = confirm(
        &workspace,
        &pending,
        shown.import_id,
        &folder.path().join("b"),
    );
    assert!(again.unwrap_err().contains("importação"));
}

#[test]
fn only_the_last_preview_can_be_confirmed() {
    let folder = temp_dir();
    let screen = Screen::new(folder.path());
    let workspace = screen.app.state::<Workspace>();
    let pending = screen.app.state::<PendingImport>();
    let first = preview(&pending, &[COLLECTION.into()]).unwrap();
    let second = preview(&pending, &[COLLECTION.into()]).unwrap();
    assert_ne!(first.import_id, second.import_id);

    let stale = confirm(
        &workspace,
        &pending,
        first.import_id,
        &folder.path().join("a"),
    );

    assert!(stale.is_err());
    assert!(!folder.path().join("a").exists());
}

#[test]
fn mock_start_reports_port_in_use() {
    let folder = temp_dir();
    let screen = Screen::new(folder.path());
    let collection_id = screen.open(DEMO);
    let taken = listener();
    let port = taken.local_addr().unwrap().port();

    let error = screen.invoke(
        "mock_start",
        json!({ "collection_id": collection_id, "environment": null, "port": port }),
    );

    assert_eq!(error.unwrap_err(), json!(format!("porta {port} em uso")));
}

#[test]
fn mock_serves_reports_hits_and_stops() {
    let folder = temp_dir();
    let screen = Screen::new(folder.path());
    let collection_id = screen.open(DEMO);
    let (sender, hits) = channel();
    screen.app.listen(MOCK_HIT, move |event| {
        let _ = sender.send(serde_json::from_str::<Value>(event.payload()).unwrap());
    });
    let port = screen.start_mock(collection_id);

    let response = get(port, "/usuarios").unwrap();

    assert!(response.starts_with("HTTP/1.1 200"), "{response}");
    assert!(response.contains("Ana"), "{response}");
    let hit = hits.recv_timeout(Duration::from_secs(5)).unwrap();
    let expected = json!({
        "collection_id": collection_id, "method": "GET", "path": "/usuarios", "status": 200
    });
    assert_eq!(hit, expected);
    screen
        .invoke("mock_stop", json!({ "collection_id": collection_id }))
        .unwrap();
    assert!(get(port, "/usuarios").is_err());
}

#[test]
fn reopening_the_collection_stops_its_mock() {
    let folder = temp_dir();
    let screen = Screen::new(folder.path());
    let collection_id = screen.open(DEMO);
    let port = screen.start_mock(collection_id);

    screen.open(DEMO);

    assert!(is_closed(port));
}

#[test]
fn opening_another_collection_stops_what_the_previous_one_was_doing() {
    let folder = temp_dir();
    let screen = Screen::new(folder.path());
    let collection_id = screen.open(DEMO);
    let port = screen.start_mock(collection_id);
    let workspace = screen.app.state::<Workspace>();
    // É a vez que `send_request` e `run_collection` esperam.
    let (_, mut cancelled) = workspace.get(collection_id).unwrap().start_send();
    let other = folder.path().join("outra");
    fs::create_dir(&other).unwrap();
    create_collection(&other, "Outra").unwrap();

    screen.open(other.to_str().unwrap());

    assert!(is_closed(port), "o mock da anterior continua na porta");
    assert_eq!(cancelled.try_recv(), Err(TryRecvError::Closed));
}
