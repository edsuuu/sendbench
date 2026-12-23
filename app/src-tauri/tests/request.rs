//! Enviar, cancelar, salvar e copiar como cURL, chamados como a tela chama.

use std::fs;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, Instant};

use sendbench_app_lib::workspace::Workspace;
use sendbench_app_lib::{on_run_event, with_commands};
use sendbench_core::http::BODY_LIMIT;
use sendbench_core::model::Variables;
use sendbench_core::test_support::{echo_hits, echo_server, sample_binary, temp_dir};
use serde_json::{Value, json};
use tauri::ipc::{CallbackFn, InvokeBody};
use tauri::test::{INVOKE_KEY, MockRuntime, get_ipc_response, mock_builder};
use tauri::test::{mock_context, noop_assets};
use tauri::webview::InvokeRequest;
use tauri::{App, Manager, RunEvent, WebviewWindow, WebviewWindowBuilder};
use tempfile::TempDir;

struct Screen {
    folder: TempDir,
    app: App<MockRuntime>,
    window: WebviewWindow<MockRuntime>,
}

impl Screen {
    fn new() -> Self {
        let folder = temp_dir();
        let workspace = Workspace::new(folder.path().join("recentes.json"))
            .with_spool_dir(folder.path().join("respostas"));
        let app = with_commands(mock_builder())
            .manage(workspace)
            .build(mock_context(noop_assets()))
            .unwrap();
        let window = WebviewWindowBuilder::new(&app, "main", Default::default())
            .build()
            .unwrap();
        let root = folder.path().join("colecao");
        fs::create_dir(&root).unwrap();
        fs::write(root.join("sendbench.yaml"), "format: 1\nname: T\n").unwrap();
        Self {
            folder,
            app,
            window,
        }
    }

    fn root(&self) -> PathBuf {
        self.folder.path().join("colecao")
    }

    fn spooled(&self) -> usize {
        let folder = self.folder.path().join("respostas");
        fs::read_dir(folder).map_or(0, |entries| entries.count())
    }

    /// Grava `a.yaml` com o caminho do eco e abre a coleção.
    fn open_with(&self, path: &str) -> usize {
        self.write_request(path);
        let workspace = self.app.state::<Workspace>();
        let opened = workspace.open(&self.root(), Variables::new()).unwrap();
        opened.collection_id
    }

    fn write_request(&self, path: &str) {
        let url = format!("{}{path}", echo_server());
        let text = format!("name: A\nmethod: GET\nurl: {url}\n");
        fs::write(self.root().join("a.yaml"), text).unwrap();
    }

    fn invoke(&self, command: &str, arguments: Value) -> Result<Value, Value> {
        invoke(&self.window, command, arguments)
    }

    fn send(&self, collection_id: usize) -> Value {
        self.invoke("send_request", send_arguments(collection_id))
            .unwrap()
    }

    /// O que o botão de salvar faz depois do diálogo, que não existe em teste.
    fn save_to(&self, collection_id: usize, destination: &Path) -> Result<(), String> {
        let open = self.app.state::<Workspace>().get(collection_id).unwrap();
        open.savable()?.write_to(destination)
    }
}

fn invoke(
    window: &WebviewWindow<MockRuntime>,
    command: &str,
    arguments: Value,
) -> Result<Value, Value> {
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
    get_ipc_response(window, request).map(|body| body.deserialize().unwrap())
}

fn send_arguments(collection_id: usize) -> Value {
    json!({
        "collection_id": collection_id,
        "rel_path": "a.yaml",
        "environment": null,
        "allowed_files": [],
    })
}

/// Espera o eco receber o pedido, para agir com o envio no ar.
fn wait_for_hit(path: &str) {
    let started = Instant::now();
    while echo_hits(path) == 0 {
        assert!(started.elapsed() < Duration::from_secs(10), "não chegou");
        thread::sleep(Duration::from_millis(10));
    }
}

#[test]
fn save_response_copies_spooled_body_byte_for_byte() {
    let size = BODY_LIMIT + 4321;
    let screen = Screen::new();
    let id = screen.open_with(&format!("/binary?size={size}"));
    let execution = screen.send(id);
    assert!(execution["response"]["body_file"].is_string());
    let destination = screen.folder.path().join("salvo.bin");
    fs::write(&destination, "antigo").unwrap();

    screen.save_to(id, &destination).unwrap();

    assert!(
        fs::read(&destination).unwrap() == sample_binary(size),
        "bytes diferentes"
    );
}

#[test]
fn save_response_writes_a_body_that_fit_in_memory() {
    let screen = Screen::new();
    let id = screen.open_with("/binary?size=300");
    screen.send(id);
    let destination = screen.folder.path().join("salvo.bin");

    screen.save_to(id, &destination).unwrap();

    assert_eq!(fs::read(destination).unwrap(), sample_binary(300));
}

#[test]
fn save_response_never_resends() {
    let path = format!("/binary?size={}", BODY_LIMIT + 1);
    let screen = Screen::new();
    let id = screen.open_with(&path);
    screen.send(id);

    for name in ["um.bin", "dois.bin"] {
        screen
            .save_to(id, &screen.folder.path().join(name))
            .unwrap();
    }

    assert_eq!(echo_hits(&path), 1);
}

#[test]
fn save_without_a_complete_response_fails_before_the_dialog() {
    let screen = Screen::new();
    let id = screen.open_with("/eco");

    let error = screen
        .invoke("save_response", json!({ "collection_id": id }))
        .unwrap_err();

    assert!(error.as_str().unwrap().contains("não há resposta"));
}

#[test]
fn spool_file_is_removed_on_next_send_and_on_exit() {
    let big = format!("/binary?size={}", BODY_LIMIT + 2);
    let screen = Screen::new();
    let id = screen.open_with(&big);
    screen.send(id);
    assert_eq!(screen.spooled(), 1);

    screen.write_request("/eco");
    screen.send(id);
    assert_eq!(screen.spooled(), 0);

    screen.write_request(&big);
    screen.send(id);
    assert_eq!(screen.spooled(), 1);
    on_run_event(screen.app.handle(), &RunEvent::Exit);
    assert_eq!(screen.spooled(), 0);
}

#[test]
fn cancel_aborts_in_flight_request() {
    let path = "/slow?ms=30000";
    let screen = Screen::new();
    let id = screen.open_with(path);
    let window = screen.window.clone();
    let sending = thread::spawn(move || invoke(&window, "send_request", send_arguments(id)));
    wait_for_hit(path);
    let started = Instant::now();

    screen
        .invoke("cancel_request", json!({ "collection_id": id }))
        .unwrap();

    let error = sending.join().unwrap().unwrap_err();
    assert_eq!(error, "envio cancelado");
    assert!(started.elapsed() < Duration::from_secs(5));
}

#[test]
fn a_new_send_aborts_the_previous_one() {
    let path = "/slow?ms=29000";
    let screen = Screen::new();
    let id = screen.open_with(path);
    let window = screen.window.clone();
    let first = thread::spawn(move || invoke(&window, "send_request", send_arguments(id)));
    wait_for_hit(path);

    screen.write_request("/eco");
    let second = screen.send(id);

    assert_eq!(second["response"]["status"], 200);
    assert_eq!(first.join().unwrap().unwrap_err(), "envio cancelado");
}

#[test]
fn settings_edited_on_disk_reach_the_next_send() {
    let screen = Screen::new();
    let id = screen.open_with("/redirect?n=2");
    assert_eq!(screen.send(id)["response"]["status"], 200);

    let manifest = "format: 1\nname: T\nsettings:\n  max_redirects: 0\n";
    fs::write(screen.root().join("sendbench.yaml"), manifest).unwrap();

    assert_eq!(screen.send(id)["response"]["status"], 302);
}

#[test]
fn copy_as_curl_returns_the_command_or_the_external_file() {
    let screen = Screen::new();
    let id = screen.open_with("/eco");

    let copied = screen.invoke("copy_as_curl", send_arguments(id)).unwrap();
    let command = copied["command"].as_str().unwrap();
    assert!(command.starts_with("curl --globoff"), "{command}");

    let secret = screen.folder.path().join("segredo.txt");
    fs::write(&secret, "x").unwrap();
    let secret = secret.canonicalize().unwrap();
    let upload = "name: A\nmethod: POST\nurl: http://a\nbody:\n  type: multipart\n  parts:\n  - type: file\n    name: f\n    path: ../segredo.txt\n";
    fs::write(screen.root().join("a.yaml"), upload).unwrap();
    let refused = screen.invoke("copy_as_curl", send_arguments(id)).unwrap();
    assert_eq!(refused, json!({ "external_file": secret }));

    let mut arguments = send_arguments(id);
    arguments["allowed_files"] = json!([secret]);
    let allowed = screen.invoke("copy_as_curl", arguments).unwrap();
    assert!(allowed["command"].as_str().unwrap().contains("segredo.txt"));
}
