//! O mock serve os exemplos das requests, só nesta máquina.

use std::fs;
use std::sync::{Arc, Mutex};

use reqwest::{Client, Method, Response};
use sendbench_core::http::build_client;
use sendbench_core::mock::{MockError, MockHandle, MockHit, serve};
use sendbench_core::model::{Collection, Settings};
use sendbench_core::store::load_collection;
use sendbench_core::test_support::{listener, temp_dir};
use serde_json::{Value, json};

const USERS: &str = r#"name: Listar
seq: 1
method: GET
url: "{{base}}/usuarios?pagina=1"
examples:
- name: cheia
  status: 200
  headers:
  - name: Content-Type
    value: application/json
  - name: X-Total
    value: "2"
  - name: Content-Length
    value: "999"
  - name: Set-Cookie
    value: a=1
  - name: Set-Cookie
    value: b=2
  body: '[{"nome":"{{nome}}","chave":"{{chave}}"}]'
- name: vazia
  status: 206
  body: "[]"
"#;

const ONE: &str = r#"name: Ver um
seq: 2
method: GET
url: http://api.exemplo.com/usuarios/:id/pedidos/{{pedido}}
examples:
- name: um
  status: 200
  body: "{{sem_valor}}"
"#;

const ME: &str = r#"name: Eu
seq: 3
method: get
url: localhost:3000/usuarios/eu/pedidos/atual%20ou%20não
examples:
- name: eu
  status: 200
  body: eu
"#;

const SILENT: &str = "name: Sem exemplo\nmethod: DELETE\nurl: \"{{base}}/usuarios\"\n";

fn collection() -> Collection {
    let dir = temp_dir();
    let files = [
        (
            "sendbench.yaml",
            "format: 1\nname: T\nvariables:\n  nome: Ana\n",
        ),
        ("environments/dev.yaml", "variables:\n  nome: Bia\n"),
        (
            "environments/dev.local.yaml",
            "variables:\n  chave: segredo-local\n",
        ),
        ("listar.yaml", USERS),
        ("um.yaml", ONE),
        ("eu.yaml", ME),
        ("sem.yaml", SILENT),
    ];
    for (path, content) in files {
        let path = dir.path().join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, content).unwrap();
    }
    load_collection(dir.path()).unwrap()
}

/// A porta sai da faixa de teste; se outro teste a pegar antes, tenta outra.
async fn start(
    environment: Option<&str>,
    on_hit: impl Fn(MockHit) + Send + Sync + Clone + 'static,
) -> MockHandle {
    let collection = collection();
    loop {
        let port = listener().local_addr().unwrap().port();
        let environment = environment.map(str::to_owned);
        match serve(collection.clone(), environment, port, on_hit.clone()).await {
            Err(MockError::PortInUse(_)) => continue,
            result => return result.unwrap(),
        }
    }
}

fn client() -> Client {
    build_client(&Settings::default()).unwrap()
}

async fn json_of(response: Response) -> Value {
    serde_json::from_slice(&response.bytes().await.unwrap()).unwrap()
}

async fn get(mock: &MockHandle, path: &str) -> Response {
    let url = format!("http://{}{path}", mock.addr);
    client().get(url).send().await.unwrap()
}

fn header<'a>(response: &'a Response, name: &str) -> &'a str {
    let value = response.headers().get(name);
    value.map_or("", |value| value.to_str().unwrap())
}

#[tokio::test]
async fn serves_status_headers_and_body_of_example() {
    let hits = Arc::new(Mutex::new(Vec::new()));
    let seen = hits.clone();
    let mock = start(Some("dev"), move |hit| seen.lock().unwrap().push(hit)).await;

    let response = get(&mock, "/usuarios?pagina=9").await;

    assert_eq!(response.status(), 200);
    assert_eq!(header(&response, "content-type"), "application/json");
    assert_eq!(header(&response, "x-total"), "2");
    assert_eq!(header(&response, "access-control-allow-origin"), "*");
    let cookies = response.headers().get_all("set-cookie").iter().count();
    assert_eq!(cookies, 2);
    // `*.local.yaml` não sai pelo mock, que qualquer página aberta consegue ler.
    let body = response.text().await.unwrap();
    assert_eq!(body, r#"[{"nome":"Bia","chave":"{{chave}}"}]"#);
    assert_eq!(
        *hits.lock().unwrap(),
        [MockHit {
            method: "GET".to_owned(),
            path: "/usuarios".to_owned(),
            status: 200
        }]
    );
    mock.stop().await;
}

#[tokio::test]
async fn path_parameter_matches_any_segment() {
    let mock = start(None, |_| {}).await;

    let any = get(&mock, "/usuarios/42/pedidos/abc").await;
    assert_eq!(any.status(), 200);
    assert_eq!(any.text().await.unwrap(), "{{sem_valor}}");
    // O trecho escrito por extenso ganha do que aceita qualquer valor.
    let exact = get(&mock, "/usuarios/eu/pedidos/atual%20ou%20n%C3%A3o").await;
    assert_eq!(exact.text().await.unwrap(), "eu");
    let trailing = get(&mock, "/usuarios/eu/pedidos/x/").await;
    assert_eq!(trailing.status(), 200);
    assert_eq!(get(&mock, "/usuarios/42/pedidos").await.status(), 404);
    mock.stop().await;
}

#[tokio::test]
async fn header_selects_named_example() {
    let mock = start(None, |_| {}).await;
    let url = format!("http://{}/usuarios", mock.addr);
    let ask = |name: &'static str| {
        let request = client().get(&url).header("X-Sendbench-Example", name);
        async move { request.send().await.unwrap() }
    };

    let empty = ask("vazia").await;
    assert_eq!(empty.status(), 206);
    assert_eq!(empty.text().await.unwrap(), "[]");
    let unknown = ask("outra").await;
    assert_eq!(unknown.status(), 404);
    let body = json_of(unknown).await;
    assert_eq!(body["examples"], json!(["cheia", "vazia"]));
    mock.stop().await;
}

#[tokio::test]
async fn unknown_route_is_404_with_route_list() {
    let mock = start(None, |_| {}).await;

    let response = get(&mock, "/nada").await;

    assert_eq!(response.status(), 404);
    assert_eq!(header(&response, "access-control-allow-origin"), "*");
    let body = json_of(response).await;
    let routes = [
        "GET /usuarios",
        "GET /usuarios/:id/pedidos/{{pedido}}",
        "GET /usuarios/eu/pedidos/atual%20ou%20não",
    ];
    assert_eq!(body["routes"], json!(routes));
    assert_eq!(mock.routes, routes);
    // Método sem exemplo é rota que não existe.
    let url = format!("http://{}/usuarios", mock.addr);
    assert_eq!(client().delete(&url).send().await.unwrap().status(), 404);
    let head = client().head(&url).send().await.unwrap();
    assert_eq!(head.status(), 200);
    mock.stop().await;
}

#[tokio::test]
async fn options_preflight_is_answered() {
    let mock = start(None, |_| {}).await;

    let response = client()
        .request(Method::OPTIONS, format!("http://{}/qualquer", mock.addr))
        .header("Origin", "http://localhost:5173")
        .header("Access-Control-Request-Method", "PATCH")
        .header("Access-Control-Request-Headers", "authorization, x-a")
        .send()
        .await
        .unwrap();

    assert_eq!(response.status(), 204);
    let allow = |name: &str| header(&response, &format!("access-control-allow-{name}")).to_owned();
    assert_eq!(allow("origin"), "http://localhost:5173");
    assert_eq!(allow("credentials"), "true");
    assert_eq!(allow("methods"), "PATCH");
    assert_eq!(allow("headers"), "authorization, x-a");
    mock.stop().await;
}

#[tokio::test]
async fn port_in_use_is_a_clear_error() {
    let taken = listener();
    let port = taken.local_addr().unwrap().port();

    let error = serve(collection(), None, port, |_| {}).await.unwrap_err();

    assert_eq!(error.to_string(), format!("porta {port} em uso"));
}

#[tokio::test]
async fn binds_only_loopback() {
    let mock = start(None, |_| {}).await;
    let port = mock.addr.port();

    assert_eq!(mock.addr.ip().to_string(), "127.0.0.1");
    let other = client().get(format!("http://[::1]:{port}/usuarios"));
    assert!(other.send().await.is_err());
    mock.stop().await;
    let stopped = client().get(format!("http://127.0.0.1:{port}/usuarios"));
    assert!(stopped.send().await.is_err());
}

#[tokio::test]
async fn unknown_environment_is_refused() {
    let port = listener().local_addr().unwrap().port();
    let error = serve(collection(), Some("prod".to_owned()), port, |_| {})
        .await
        .unwrap_err();
    assert_eq!(error.to_string(), "o ambiente \"prod\" não existe");
}
