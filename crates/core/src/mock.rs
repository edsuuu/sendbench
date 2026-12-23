//! Serve os exemplos salvos nas requests, só em `127.0.0.1`. Não roda script.

use std::io;
use std::net::{Ipv4Addr, SocketAddr};
use std::sync::Arc;
use std::time::Duration;

use axum::Router;
use axum::body::Body;
use axum::extract::{Request, State};
use axum::http::header::{self, HeaderMap, HeaderName, HeaderValue};
use axum::http::{Method, StatusCode};
use axum::response::Response;
use percent_encoding::percent_decode_str;
use serde::Serialize;
use serde_json::{Value, json};
use tokio::net::TcpListener;
use tokio::sync::oneshot;
use tokio::task::JoinHandle;

use crate::model::{Collection, Environment, Example, Node, Variables};
use crate::variables::{Scope, interpolate};

/// Escolhe o exemplo pelo nome. Sem ele sai o primeiro.
pub const EXAMPLE_HEADER: &str = "x-requisita-example";
const STOP_WAIT: Duration = Duration::from_secs(1);
/// Descrevem a mensagem original, não a que o mock manda.
const FRAMING: &[&str] = &[
    "connection",
    "content-encoding",
    "content-length",
    "keep-alive",
    "trailer",
    "transfer-encoding",
    "upgrade",
];

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct MockHit {
    pub method: String,
    pub path: String,
    pub status: u16,
}

#[derive(Debug, thiserror::Error)]
pub enum MockError {
    #[error("porta {0} em uso")]
    PortInUse(u16),
    #[error("o ambiente \"{0}\" não existe")]
    UnknownEnvironment(String),
    #[error("não consegui ligar o mock: {0}")]
    Io(#[from] io::Error),
}

/// O mock no ar. Largar isto também o desliga.
#[derive(Debug)]
pub struct MockHandle {
    pub addr: SocketAddr,
    /// `GET /usuarios/:id`, na ordem da coleção.
    pub routes: Vec<String>,
    shutdown: oneshot::Sender<()>,
    server: JoinHandle<()>,
}

impl MockHandle {
    /// Volta quando a porta já está livre.
    pub async fn stop(self) {
        let Self {
            shutdown,
            mut server,
            ..
        } = self;
        // Erro aqui é o servidor que já parou.
        let _ = shutdown.send(());
        if tokio::time::timeout(STOP_WAIT, &mut server).await.is_err() {
            server.abort();
        }
    }
}

struct Route {
    method: String,
    /// `None` aceita qualquer valor: `:id` ou `{{var}}`.
    segments: Vec<Option<String>>,
    label: String,
    examples: Vec<Example>,
}

impl Route {
    fn matches(&self, method: &str, path: &[String]) -> bool {
        self.method == method
            && self.segments.len() == path.len()
            && self
                .segments
                .iter()
                .zip(path)
                .all(|(wanted, got)| wanted.as_ref().is_none_or(|wanted| wanted == got))
    }

    fn wildcards(&self) -> usize {
        self.segments.iter().filter(|s| s.is_none()).count()
    }
}

struct Mock {
    routes: Vec<Route>,
    scope: Scope,
    on_hit: Box<dyn Fn(MockHit) + Send + Sync>,
}

/// Serve a coleção como está agora. `*.local.yaml` fica de fora: qualquer página
/// aberta no navegador consegue ler o mock.
///
/// # Errors
/// Porta ocupada ou ambiente que não existe.
pub async fn serve(
    collection: Collection,
    environment: Option<String>,
    port: u16,
    on_hit: impl Fn(MockHit) + Send + Sync + 'static,
) -> Result<MockHandle, MockError> {
    let environment = match environment {
        None => None,
        Some(name) => {
            let found = collection.environment(&name);
            let found = found.ok_or(MockError::UnknownEnvironment(name))?;
            Some(Environment {
                local_variables: Variables::new(),
                ..found.clone()
            })
        }
    };
    let mut routes = Vec::new();
    add_routes(&collection.children, &mut routes);
    let labels = routes.iter().map(|route| route.label.clone()).collect();
    let mock = Mock {
        routes,
        scope: Scope::layered(
            &collection.manifest.variables,
            environment.as_ref(),
            &Variables::new(),
            &Variables::new(),
        ),
        on_hit: Box::new(on_hit),
    };

    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, port))
        .await
        .map_err(|error| match error.kind() {
            io::ErrorKind::AddrInUse => MockError::PortInUse(port),
            _ => MockError::Io(error),
        })?;
    let addr = listener.local_addr()?;
    let router = Router::new().fallback(answer).with_state(Arc::new(mock));
    let (shutdown, stopped) = oneshot::channel::<()>();
    let server = axum::serve(listener, router).with_graceful_shutdown(async {
        let _ = stopped.await;
    });
    let server = tokio::spawn(async move {
        if let Err(error) = server.await {
            eprintln!("[ERRO] o mock parou: {error}");
        }
    });
    Ok(MockHandle {
        addr,
        routes: labels,
        shutdown,
        server,
    })
}

/// Só request com exemplo vira rota.
fn add_routes(nodes: &[Node], routes: &mut Vec<Route>) {
    for node in nodes {
        match node {
            Node::Folder(folder) => add_routes(&folder.children, routes),
            Node::Request(node) if !node.request.examples.is_empty() => {
                let request = &node.request;
                let method = request.method.to_uppercase();
                let segments: Vec<_> = segments(path_of(&request.url)).collect();
                let label = format!("{method} /{}", segments.join("/"));
                let segments = segments
                    .into_iter()
                    .map(|segment| {
                        let is_any = segment.starts_with(':') || segment.contains("{{");
                        (!is_any).then(|| decode(segment))
                    })
                    .collect();
                routes.push(Route {
                    method,
                    segments,
                    label,
                    examples: request.examples.clone(),
                });
            }
            Node::Request(_) => {}
        }
    }
}

/// O caminho de uma URL como escrita: sem esquema, host, variável inicial e query.
fn path_of(url: &str) -> &str {
    let url = url.trim();
    let url = url.split(['?', '#']).next().unwrap_or_default();
    let rest = match url.split_once("://") {
        Some((scheme, rest)) if !scheme.contains('/') => rest,
        _ => url,
    };
    if rest.starts_with('/') {
        return rest;
    }
    rest.find('/').map_or("", |start| &rest[start..])
}

/// Barra no fim ou repetida não muda a rota.
fn segments(path: &str) -> impl Iterator<Item = &str> {
    path.split('/').filter(|segment| !segment.is_empty())
}

fn decode(segment: &str) -> String {
    percent_decode_str(segment).decode_utf8_lossy().into_owned()
}

async fn answer(State(mock): State<Arc<Mock>>, request: Request) -> Response {
    let method = request.method();
    let path = request.uri().path();
    let mut response = mock.respond(method, path, request.headers());
    allow_any_page(&mut response, request.headers());
    (mock.on_hit)(MockHit {
        method: method.to_string(),
        path: path.to_owned(),
        status: response.status().as_u16(),
    });
    response
}

impl Mock {
    fn respond(&self, method: &Method, path: &str, headers: &HeaderMap) -> Response {
        let wanted: Vec<_> = segments(path).map(decode).collect();
        let find = |method: &str| {
            let routes = self.routes.iter();
            routes
                .filter(|route| route.matches(method, &wanted))
                .collect::<Vec<_>>()
        };
        let mut found = find(method.as_str());
        if found.is_empty() && method == Method::HEAD {
            found = find("GET");
        }
        if found.is_empty() && method == Method::OPTIONS {
            return preflight(headers);
        }
        // O trecho escrito por extenso ganha do que aceita qualquer valor.
        let Some(closest) = found.iter().map(|route| route.wildcards()).min() else {
            let routes: Vec<_> = self.routes.iter().map(|route| &route.label).collect();
            let body = json!({
                "error": "rota não encontrada",
                "method": method.as_str(),
                "path": path,
                "routes": routes,
            });
            return failure(StatusCode::NOT_FOUND, &body);
        };
        let mut examples = found
            .iter()
            .filter(|route| route.wildcards() == closest)
            .flat_map(|route| &route.examples);
        let chosen = match headers.get(EXAMPLE_HEADER) {
            None => examples.next(),
            Some(name) => examples
                .clone()
                .find(|example| example.name.as_bytes() == name.as_bytes()),
        };
        match chosen {
            Some(example) => self.example(example),
            None => {
                let names: Vec<_> = examples.map(|example| &example.name).collect();
                let body = json!({ "error": "exemplo não encontrado", "examples": names });
                failure(StatusCode::NOT_FOUND, &body)
            }
        }
    }

    fn example(&self, example: &Example) -> Response {
        let invalid = |what: &str| {
            let message = format!("o exemplo \"{}\" tem {what} inválido", example.name);
            failure(
                StatusCode::INTERNAL_SERVER_ERROR,
                &json!({ "error": message }),
            )
        };
        let status = StatusCode::from_u16(example.status)
            .ok()
            .filter(|status| !status.is_informational());
        let Some(status) = status else {
            return invalid("status");
        };
        let mut response = Response::new(Body::from(self.fill(&example.body)));
        *response.status_mut() = status;
        for field in &example.headers {
            let lower = field.name.to_ascii_lowercase();
            let is_ours = lower.starts_with("access-control-");
            if field.disabled || is_ours || FRAMING.contains(&lower.as_str()) {
                continue;
            }
            let name = HeaderName::try_from(&field.name);
            let value = HeaderValue::try_from(self.fill(&field.value));
            let (Ok(name), Ok(value)) = (name, value) else {
                return invalid("um header");
            };
            response.headers_mut().append(name, value);
        }
        response
    }

    /// Troca o que tem valor; o resto fica escrito, para a pessoa ver o que faltou.
    fn fill(&self, text: &str) -> String {
        let mut output = String::new();
        let mut rest = text;
        while let Some(start) = rest.find("{{") {
            let Some(length) = rest[start..].find("}}") else {
                break;
            };
            let (before, from_start) = rest.split_at(start);
            let (placeholder, after) = from_start.split_at(length + 2);
            output.push_str(before);
            match interpolate(placeholder, &self.scope) {
                Ok(value) => output.push_str(&value),
                Err(_) => output.push_str(placeholder),
            }
            rest = after;
        }
        output + rest
    }
}

fn failure(status: StatusCode, body: &Value) -> Response {
    let mut response = Response::new(Body::from(body.to_string()));
    *response.status_mut() = status;
    let json = HeaderValue::from_static("application/json");
    response.headers_mut().insert(header::CONTENT_TYPE, json);
    response
}

fn preflight(asked: &HeaderMap) -> Response {
    let mut response = Response::new(Body::empty());
    *response.status_mut() = StatusCode::NO_CONTENT;
    let echo = |name: HeaderName, fallback: &'static str| {
        let value = asked.get(name).cloned();
        value.unwrap_or_else(|| HeaderValue::from_static(fallback))
    };
    let methods = echo(
        header::ACCESS_CONTROL_REQUEST_METHOD,
        "GET, POST, PUT, PATCH, DELETE",
    );
    let allowed = echo(header::ACCESS_CONTROL_REQUEST_HEADERS, "*");
    let headers = response.headers_mut();
    headers.insert(header::ACCESS_CONTROL_ALLOW_METHODS, methods);
    headers.insert(header::ACCESS_CONTROL_ALLOW_HEADERS, allowed);
    response
}

/// CORS aberto, inclusive com cookie, que o navegador só aceita com a origem escrita.
fn allow_any_page(response: &mut Response, asked: &HeaderMap) {
    let exposed: Vec<_> = response.headers().keys().map(HeaderName::as_str).collect();
    let exposed = HeaderValue::try_from(exposed.join(", "));
    let headers = response.headers_mut();
    if let Ok(exposed) = exposed {
        headers.insert(header::ACCESS_CONTROL_EXPOSE_HEADERS, exposed);
    }
    let Some(origin) = asked.get(header::ORIGIN) else {
        let any = HeaderValue::from_static("*");
        headers.insert(header::ACCESS_CONTROL_ALLOW_ORIGIN, any);
        return;
    };
    headers.insert(header::ACCESS_CONTROL_ALLOW_ORIGIN, origin.clone());
    let yes = HeaderValue::from_static("true");
    headers.insert(header::ACCESS_CONTROL_ALLOW_CREDENTIALS, yes);
    headers.insert(header::VARY, HeaderValue::from_static("Origin"));
}
