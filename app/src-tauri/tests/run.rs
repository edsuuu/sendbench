//! Rodar a coleção pelo comando, como a tela faz, com os eventos de andamento.

use std::fs;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, channel};
use std::thread;
use std::time::{Duration, Instant};

use requisita_app_lib::commands::run::RUN_PROGRESS;
use requisita_app_lib::with_commands;
use requisita_app_lib::workspace::Workspace;
use requisita_core::http::BODY_LIMIT;
use requisita_core::model::Variables;
use requisita_core::test_support::{echo_hits, echo_server, temp_dir};
use serde_json::{Value, json};
use tauri::ipc::{CallbackFn, InvokeBody};
use tauri::test::{INVOKE_KEY, MockRuntime, get_ipc_response, mock_builder};
use tauri::test::{mock_context, noop_assets};
use tauri::webview::InvokeRequest;
use tauri::{App, Listener, Manager, WebviewWindow, WebviewWindowBuilder};
use tempfile::TempDir;

struct Screen {
    folder: TempDir,
    app: App<MockRuntime>,
    window: WebviewWindow<MockRuntime>,
    progress: Receiver<Value>,
}

impl Screen {
    /// Abre uma coleção com estes arquivos; `{eco}` vira o endereço do eco.
    fn open(files: &[(&str, &str)]) -> Self {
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
        let (sender, progress) = channel();
        app.listen(RUN_PROGRESS, move |event| {
            let _ = sender.send(serde_json::from_str(event.payload()).unwrap());
        });
        let screen = Self {
            folder,
            app,
            window,
            progress,
        };
        screen.write("requisita.yaml", "format: 1\nname: T\n");
        for (path, content) in files {
            screen.write(path, content);
        }
        let workspace = screen.app.state::<Workspace>();
        workspace.open(&screen.root(), Variables::new()).unwrap();
        screen
    }

    fn root(&self) -> PathBuf {
        self.folder.path().join("colecao")
    }

    fn write(&self, path: &str, content: &str) {
        let path = self.root().join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, content.replace("{eco}", echo_server())).unwrap();
    }

    fn run(&self, folder: Option<&str>, environment: Option<&str>) -> Result<Value, Value> {
        invoke(
            &self.window,
            "run_collection",
            arguments(folder, environment),
        )
    }

    fn send(&self, rel_path: &str, environment: &str) -> Value {
        let arguments = json!({
            "collection_id": 0,
            "rel_path": rel_path,
            "environment": environment,
            "allowed_files": [],
        });
        invoke(&self.window, "send_request", arguments).unwrap()
    }
}

fn arguments(folder: Option<&str>, environment: Option<&str>) -> Value {
    json!({ "collection_id": 0, "folder": folder, "environment": environment })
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

fn wait_for_hit(path: &str) {
    let started = Instant::now();
    while echo_hits(path) == 0 {
        assert!(started.elapsed() < Duration::from_secs(10), "não chegou");
        thread::sleep(Duration::from_millis(10));
    }
}

#[test]
fn run_emits_progress_in_order_and_returns_the_summary() {
    let screen = Screen::open(&[
        (
            "a.yaml",
            "name: A\nseq: 1\nmethod: GET\nurl: \"{eco}/a\"\nafter: |\n  rq.collectionVariables.set('id', 7);\n  rq.test('bom', () => {});\n",
        ),
        (
            "b.yaml",
            "name: B\nseq: 2\nmethod: GET\nurl: \"{eco}/b/{{id}}\"\nafter: |\n  rq.test('ruim', () => rq.response.to.have.status(201));\n",
        ),
    ]);

    let summary = screen.run(None, None).unwrap();

    let expected = json!({
        "requests": 2, "executed": 2, "failed": 1, "tests": 2, "tests_failed": 1,
    });
    assert_eq!(summary, expected);
    assert_eq!(echo_hits("/b/7"), 1);
    let events: Vec<Value> = screen.progress.try_iter().collect();
    assert_eq!(events.len(), 2);
    assert_eq!(events[0]["path"], "a.yaml");
    assert_eq!(events[0]["passed"], true);
    assert_eq!(events[1]["passed"], false);
    assert_eq!(events[1]["status"], 200);
    assert!(events[1].get("response").is_none());
}

#[test]
fn refused_run_lists_the_reasons_and_sends_nothing() {
    let screen = Screen::open(&[
        ("a.yaml", "name: A\nmethod: GET\nurl: \"{eco}/recusada\"\n"),
        ("b.yaml", "name: [\n"),
    ]);

    let error = screen.run(None, Some("prod")).unwrap_err();

    let reasons = error["refused"].as_array().unwrap();
    assert_eq!(reasons.len(), 2, "{error}");
    assert!(reasons[0].as_str().unwrap().starts_with("b.yaml"));
    assert_eq!(echo_hits("/recusada"), 0);
    assert_eq!(screen.progress.try_iter().count(), 0);
}

#[test]
fn cancel_stops_the_run() {
    let path = "/slow?ms=30000";
    let request = format!("name: A\nseq: 1\nmethod: GET\nurl: \"{{eco}}{path}\"\n");
    let screen = Screen::open(&[
        ("a.yaml", &request),
        (
            "b.yaml",
            "name: B\nseq: 2\nmethod: GET\nurl: \"{eco}/nao-chega\"\n",
        ),
    ]);
    let window = screen.window.clone();
    let running = thread::spawn(move || invoke(&window, "run_collection", arguments(None, None)));
    wait_for_hit(path);

    let cancel = json!({ "collection_id": 0 });
    invoke(&screen.window, "cancel_request", cancel).unwrap();

    let error = running.join().unwrap().unwrap_err();
    assert_eq!(error, json!({ "failed": "envio cancelado" }));
    assert_eq!(echo_hits("/nao-chega"), 0);
}

#[test]
fn run_leaves_no_big_response_behind() {
    let size = BODY_LIMIT + 1;
    let request = format!("name: A\nmethod: GET\nurl: \"{{eco}}/binary?size={size}\"\n");
    let screen = Screen::open(&[("a.yaml", &request)]);

    screen.run(None, None).unwrap();

    assert!(!screen.folder.path().join("respostas").exists());
}

#[test]
fn environment_set_reaches_the_disk_and_a_later_edit_wins() {
    let screen = Screen::open(&[
        (
            "a.yaml",
            "name: A\nmethod: GET\nurl: \"{eco}/a\"\nafter: |\n  rq.environment.set('token', 'do-script');\n",
        ),
        (
            "b.yaml",
            "name: B\nseq: 1\nmethod: GET\nurl: \"{eco}/{{token}}\"\n",
        ),
        ("environments/dev.yaml", "variables: {}\n"),
    ]);
    let local = screen.root().join("environments/dev.local.yaml");

    screen.run(None, Some("dev")).unwrap();
    assert_eq!(echo_hits("/do-script"), 1);
    let saved = fs::read_to_string(&local).unwrap();
    assert_eq!(saved, "variables:\n  token: do-script\n");

    fs::write(&local, "variables:\n  token: da-pessoa\n").unwrap();
    let execution = screen.send("b.yaml", "dev");
    let url = execution["request"]["url"].as_str().unwrap();
    assert!(url.ends_with("/da-pessoa"), "{url}");
}

#[test]
fn the_app_answers_while_a_script_loops() {
    let screen = Screen::open(&[(
        "a.yaml",
        "name: A\nmethod: GET\nurl: \"{eco}/a\"\nbefore: |\n  while (true) {}\n",
    )]);
    let window = screen.window.clone();
    let running = thread::spawn(move || invoke(&window, "run_collection", arguments(None, None)));
    thread::sleep(Duration::from_millis(500));

    let started = Instant::now();
    let collection = json!({ "collection_id": 0 });
    invoke(&screen.window, "reload_collection", collection).unwrap();
    assert!(started.elapsed() < Duration::from_secs(2));
    assert!(!running.is_finished());

    running.join().unwrap().unwrap();
    let event = screen.progress.try_recv().unwrap();
    assert!(event["error"].as_str().unwrap().contains("5000 ms"));
}
