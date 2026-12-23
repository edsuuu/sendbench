//! Apoio a testes e a medidas: porta livre, servidor de eco e pasta temporária.
//! Só existe com a feature `test-support`.

use std::collections::BTreeMap;
use std::io;
use std::net::{SocketAddr, TcpListener};
use std::sync::{Mutex, OnceLock, PoisonError};
use std::time::{Duration, Instant};

use axum::Router;
use axum::body::Bytes;
use axum::extract::{DefaultBodyLimit, Query, Request};
use axum::http::{HeaderMap, Method, StatusCode, Uri, header};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use base64::{Engine, engine::general_purpose::STANDARD};
use serde_json::json;

const PORT_WAIT: Duration = Duration::from_secs(60);
static HITS: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// Porta livre em `127.0.0.1`. Com `REQUISITA_TEST_PORTS=4130-4139` usa só essa
/// faixa e espera uma vagar; sem a variável o sistema escolhe.
///
/// # Panics
/// Se a faixa é inválida ou nenhuma porta vaga em um minuto.
pub fn listener() -> TcpListener {
    let Ok(range) = std::env::var("REQUISITA_TEST_PORTS") else {
        return TcpListener::bind(("127.0.0.1", 0)).expect("sem porta livre");
    };
    let (first, last) = range
        .split_once('-')
        .and_then(|(first, last)| Some((first.parse().ok()?, last.parse().ok()?)))
        .expect("REQUISITA_TEST_PORTS precisa ser algo como 4130-4139");
    let started = Instant::now();
    loop {
        let free = (first..=last).find_map(|port: u16| TcpListener::bind(("127.0.0.1", port)).ok());
        if let Some(listener) = free {
            return listener;
        }
        assert!(
            started.elapsed() < PORT_WAIT,
            "nenhuma porta livre em {range}"
        );
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// Pasta apagada ao sair de escopo, dentro de `$TMPDIR`.
///
/// # Panics
/// Se `$TMPDIR` não aceita escrita.
pub fn temp_dir() -> tempfile::TempDir {
    tempfile::tempdir().expect("não criou pasta temporária")
}

/// Endereço do eco deste processo, por exemplo `http://127.0.0.1:4130`.
///
/// Roda em thread própria porque cada teste tem o seu runtime.
///
/// # Panics
/// Se o servidor não sobe.
pub fn echo_server() -> &'static str {
    static ADDRESS: OnceLock<String> = OnceLock::new();
    ADDRESS.get_or_init(|| {
        let listener = listener();
        let address = listener.local_addr().expect("porta sem endereço");
        std::thread::spawn(move || serve_echo(listener).expect("o eco parou"));
        format!("http://{address}")
    })
}

/// Atende até o processo terminar.
///
/// # Errors
/// Se o runtime ou o servidor não sobem.
pub fn serve_echo(listener: TcpListener) -> io::Result<()> {
    listener.set_nonblocking(true)?;
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    runtime.block_on(async {
        let listener = tokio::net::TcpListener::from_std(listener)?;
        let router = Router::new()
            .route("/bytes", get(bytes))
            .route("/binary", get(binary))
            .route("/redirect", get(redirect))
            .route("/cookie", get(cookie))
            .route("/slow", get(slow))
            .fallback(echo)
            .layer(DefaultBodyLimit::disable())
            .layer(middleware::from_fn(count_hit));
        axum::serve(listener, router).await
    })
}

/// Quantas vezes o eco deste processo atendeu este caminho, com a query.
pub fn echo_hits(path_and_query: &str) -> usize {
    let hits = HITS.lock().unwrap_or_else(PoisonError::into_inner);
    hits.iter().filter(|hit| *hit == path_and_query).count()
}

/// # Errors
/// Se a porta está ocupada.
pub fn bind(port: u16) -> io::Result<TcpListener> {
    TcpListener::bind(SocketAddr::from(([127, 0, 0, 1], port)))
}

async fn echo(
    method: Method,
    uri: Uri,
    Query(query): Query<Vec<(String, String)>>,
    headers: HeaderMap,
    body: Bytes,
) -> impl IntoResponse {
    let headers: BTreeMap<&str, _> = headers
        .iter()
        .map(|(name, value)| (name.as_str(), String::from_utf8_lossy(value.as_bytes())))
        .collect();
    axum::Json(json!({
        "method": method.as_str(),
        "path": uri.path(),
        "query": query,
        "headers": headers,
        "body": String::from_utf8_lossy(&body),
        "body_base64": STANDARD.encode(&body),
    }))
}

async fn count_hit(request: Request, next: Next) -> Response {
    let hit = request.uri().to_string();
    HITS.lock()
        .unwrap_or_else(PoisonError::into_inner)
        .push(hit);
    next.run(request).await
}

/// `/binary?size=N` devolve bytes que não são texto.
async fn binary(Query(query): Query<BTreeMap<String, String>>) -> impl IntoResponse {
    let size = query.get("size").and_then(|size| size.parse().ok());
    (
        [(header::CONTENT_TYPE, "application/octet-stream")],
        sample_binary(size.unwrap_or(1024)),
    )
}

/// `/redirect?n=N` redireciona N vezes antes de responder.
async fn redirect(Query(query): Query<BTreeMap<String, u32>>) -> Response {
    match query.get("n").copied().unwrap_or_default() {
        0 => "chegou".into_response(),
        left => {
            let next = format!("/redirect?n={}", left - 1);
            (StatusCode::FOUND, [(header::LOCATION, next)]).into_response()
        }
    }
}

async fn cookie() -> impl IntoResponse {
    (
        [(header::SET_COOKIE, "sessao=segredo-do-cookie; Path=/")],
        "ok",
    )
}

/// `/slow?ms=N` demora N milissegundos para responder.
async fn slow(Query(query): Query<BTreeMap<String, u64>>) -> &'static str {
    let millis = query.get("ms").copied().unwrap_or_default();
    tokio::time::sleep(Duration::from_millis(millis)).await;
    "ok"
}

/// `size` bytes, iguais a cada chamada, sem ser texto.
pub fn sample_binary(size: usize) -> Vec<u8> {
    (0..size).map(|index| (index % 251) as u8 ^ 0xa5).collect()
}

/// `/bytes?size=N&lines=1` devolve JSON minificado; `lines=muitas`, um campo por linha.
async fn bytes(Query(query): Query<BTreeMap<String, String>>) -> impl IntoResponse {
    let size = query.get("size").and_then(|size| size.parse().ok());
    let single_line = query.get("lines").is_none_or(|lines| lines == "1");
    (
        [(header::CONTENT_TYPE, "application/json")],
        sample_json(size.unwrap_or(1024), single_line),
    )
}

/// JSON válido com exatamente `size` bytes (mínimo 4), igual a cada chamada.
pub fn sample_json(size: usize, single_line: bool) -> String {
    const TAIL: &str = "\"\"]";
    let size = size.max(TAIL.len() + 1);
    let mut text = String::with_capacity(size);
    text.push('[');
    for id in 0.. {
        let active = id % 3 == 0;
        let record = if single_line {
            format!(r#"{{"id":{id},"nome":"item {id}","ativo":{active}}},"#)
        } else {
            format!(
                "\n  {{\n    \"id\": {id},\n    \"nome\": \"item {id}\",\n    \"ativo\": {active}\n  }},"
            )
        };
        if text.len() + record.len() + TAIL.len() > size {
            break;
        }
        text.push_str(&record);
    }
    let padding = size - text.len() - TAIL.len();
    text.push('"');
    text.extend(std::iter::repeat_n('x', padding));
    text.push_str("\"]");
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sample_json_is_valid_and_has_the_exact_size() {
        for (size, single_line) in [(4, true), (200, true), (5000, true), (5000, false)] {
            let text = sample_json(size, single_line);
            assert_eq!(text.len(), size);
            assert!(serde_json::from_str::<serde_json::Value>(&text).is_ok());
            assert_eq!(text.lines().count() == 1, single_line);
        }
    }
}
