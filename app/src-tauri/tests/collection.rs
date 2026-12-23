//! Os comandos chamados como a tela chama: por JSON, passando pelo IPC do Tauri.

use std::fs;
use std::path::Path;

use sendbench_app_lib::with_commands;
use sendbench_app_lib::workspace::Workspace;
use sendbench_core::model::Variables;
use sendbench_core::store::create_collection;
use sendbench_core::test_support::temp_dir;
use serde_json::{Value, json};
use tauri::ipc::{CallbackFn, InvokeBody};
use tauri::test::{INVOKE_KEY, MockRuntime, get_ipc_response, mock_builder};
use tauri::test::{mock_context, noop_assets};
use tauri::webview::InvokeRequest;
use tauri::{App, Manager, WebviewWindow, WebviewWindowBuilder};

const REQUEST: &str = "name: A\nmethod: GET\nurl: http://a\n";

struct Screen {
    app: App<MockRuntime>,
    window: WebviewWindow<MockRuntime>,
}

impl Screen {
    fn new(recents_file: &Path) -> Self {
        let app = with_commands(mock_builder())
            .manage(Workspace::new(recents_file.to_owned()))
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

    /// Abre sem o diálogo do sistema, que não existe em teste.
    fn open(&self, root: &Path) -> usize {
        let workspace = self.app.state::<Workspace>();
        let opened = workspace.open(root, Variables::new()).unwrap();
        workspace.remember(&opened.collection.root);
        opened.collection_id
    }
}

fn collection(request: &str) -> tempfile::TempDir {
    let dir = temp_dir();
    create_collection(dir.path(), "Demo").unwrap();
    fs::write(dir.path().join("a.yaml"), request).unwrap();
    dir
}

fn request(name: &str) -> Value {
    json!({ "request": { "name": name, "method": "GET", "url": "http://a" } })
}

fn write(id: usize, path: &str, reformat: &str) -> Value {
    json!({ "collection_id": id, "rel_path": path, "node": request("B"), "reformat": reformat })
}

#[test]
fn rejects_unknown_collection_id_and_path_outside_root() {
    let (config, dir) = (temp_dir(), collection(REQUEST));
    let screen = Screen::new(&config.path().join("recentes.json"));
    let id = screen.open(dir.path());

    let unknown = screen.invoke("write_node", write(id + 1, "a.yaml", "allow"));
    assert_eq!(unknown, Err(json!("a coleção não está aberta")));
    let reload = screen.invoke("reload_collection", json!({ "collection_id": id + 1 }));
    assert_eq!(reload, Err(json!("a coleção não está aberta")));

    for path in ["../a.yaml", "/etc/hosts.yaml", "sendbench.yaml"] {
        let refused = screen.invoke("write_node", write(id, path, "allow"));
        let message = refused.unwrap_err().as_str().unwrap().to_owned();
        assert!(message.contains("não é um caminho válido"), "{message}");
        let arguments = json!({ "collection_id": id, "rel_path": path });
        assert!(screen.invoke("delete_node", arguments).is_err());
    }
    assert_eq!(
        fs::read_to_string(dir.path().join("a.yaml")).unwrap(),
        REQUEST
    );
}

#[test]
fn open_recent_only_accepts_listed_path() {
    let (config, known, other) = (temp_dir(), collection(REQUEST), collection(REQUEST));
    let file = config.path().join("app/recentes.json");
    Screen::new(&file).open(known.path());

    // Outra execução do app: a lista vem do disco.
    let screen = Screen::new(&file);
    let recents = screen.invoke("recent_collections", json!({})).unwrap();
    let listed = known.path().canonicalize().unwrap();
    assert_eq!(recents, json!([listed]));

    let opened = screen.invoke("open_recent", json!({ "path": listed }));
    assert_eq!(opened.unwrap()["collection"]["manifest"]["name"], "Demo");

    let unlisted = other.path().canonicalize().unwrap();
    let around = listed.join("..").join(unlisted.file_name().unwrap());
    for path in [unlisted, around] {
        let refused = screen.invoke("open_recent", json!({ "path": path }));
        let message = json!("a pasta não está na lista de recentes");
        assert_eq!(refused.unwrap_err(), message);
    }
}

#[test]
fn recents_keep_the_ten_newest_without_repeating() {
    let config = temp_dir();
    let workspace = Workspace::new(config.path().join("recentes.json"));
    for index in (0..12).chain([5]) {
        workspace.remember(Path::new(&format!("/c/{index}")));
    }
    let numbers = [5, 11, 10, 9, 8, 7, 6, 4, 3, 2];
    assert_eq!(workspace.recents(), numbers.map(|n| format!("/c/{n}")));
}

#[test]
fn broken_recents_file_does_not_stop_the_app() {
    let config = temp_dir();
    let file = config.path().join("recentes.json");
    fs::write(&file, "[\"/a\"").unwrap();
    assert!(Workspace::new(file).recents().is_empty());
}

#[test]
fn write_node_passes_reformat_through() {
    let commented = format!("# meu\n{REQUEST}");
    let (config, dir) = (temp_dir(), collection(&commented));
    let screen = Screen::new(&config.path().join("recentes.json"));
    let id = screen.open(dir.path());
    let read = || fs::read_to_string(dir.path().join("a.yaml")).unwrap();

    let refused = screen.invoke("write_node", write(id, "a.yaml", "refuse"));
    let message = refused.unwrap_err().as_str().unwrap().to_owned();
    assert!(message.contains("comentários"), "{message}");
    assert_eq!(read(), commented);

    let allowed = screen.invoke("write_node", write(id, "a.yaml", "allow"));
    assert_eq!(allowed, Ok(json!("saved")));
    assert_eq!(read(), REQUEST.replace("name: A", "name: B"));
    let again = screen.invoke("write_node", write(id, "a.yaml", "refuse"));
    assert_eq!(again, Ok(json!("unchanged")));
}

#[test]
fn screen_creates_moves_deletes_and_edits_environments() {
    let (config, dir) = (temp_dir(), collection(REQUEST));
    let screen = Screen::new(&config.path().join("recentes.json"));
    let id = screen.open(dir.path());
    let call = |command: &str, mut arguments: Value| {
        arguments["collection_id"] = json!(id);
        screen.invoke(command, arguments)
    };

    let folder = json!({ "parent": "", "node": { "folder": { "name": "Usuários" } } });
    assert_eq!(call("create_node", folder), Ok(json!("usuarios")));
    let created = call(
        "create_node",
        json!({ "parent": "usuarios", "node": request("Criar") }),
    );
    assert_eq!(created, Ok(json!("usuarios/criar.yaml")));
    let moved = json!({ "from": "a.yaml", "to": "usuarios/a.yaml", "seq": 2 });
    assert_eq!(call("move_node", moved), Ok(Value::Null));
    let deleted = call("delete_node", json!({ "rel_path": "usuarios/criar.yaml" }));
    assert_eq!(deleted, Ok(Value::Null));
    let name = call("create_environment", json!({ "name": "Dev" }));
    assert_eq!(name, Ok(json!("dev")));
    let environment = json!({
        "name": "dev",
        "variables": { "base": "http://a" },
        "local_variables": { "token": "abc" },
    });
    let saved = json!({ "environment": environment, "reformat": "refuse" });
    assert_eq!(call("save_environment", saved), Ok(json!("saved")));

    let loaded = call("reload_collection", json!({})).unwrap();
    let children = loaded["children"][0]["children"].as_array().unwrap();
    assert_eq!(children.len(), 1);
    assert_eq!(children[0]["path"], "usuarios/a.yaml");
    assert_eq!(children[0]["request"]["seq"], 2);
    let variables = &loaded["environments"][0]["local_variables"];
    assert_eq!(variables["token"], "abc");
}
