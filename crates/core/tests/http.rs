//! Envio de ponta a ponta contra o eco local.

use std::fs;
use std::path::{Path, PathBuf};

use sendbench_core::execute::{Session, execute_request};
use sendbench_core::http::{BODY_LIMIT, build_client};
use sendbench_core::model::{
    ApiKeyPlace, Auth, Body, Collection, Execution, Field, Folder, FolderNode, Node, Part, Request,
    RequestNode, Settings, Variables,
};
use sendbench_core::test_support::{echo_server, listener, sample_binary, temp_dir};
use serde_json::{Value, json};
use tempfile::TempDir;

/// Uma coleção em memória com a raiz numa pasta temporária de verdade.
struct Case {
    folder: TempDir,
    collection: Collection,
    session: Session,
}

impl Case {
    fn new(request: Request) -> Self {
        Self::with_settings(request, Settings::default())
    }

    fn with_settings(request: Request, settings: Settings) -> Self {
        let folder = temp_dir();
        let root = folder.path().join("colecao");
        fs::create_dir(&root).unwrap();
        let session = Session::new(build_client(&settings).unwrap());
        let mut collection = Collection {
            root,
            children: vec![Node::Request(RequestNode {
                path: "a.yaml".to_owned(),
                lossy: false,
                request,
            })],
            ..Collection::default()
        };
        collection.manifest.settings = settings;
        Self {
            folder,
            collection,
            session,
        }
    }

    fn root(&self) -> &Path {
        &self.collection.root
    }

    async fn send(&mut self) -> Execution {
        execute_request(&self.collection, "a.yaml", &mut self.session).await
    }

    async fn echo(&mut self) -> Value {
        echoed(&self.send().await)
    }
}

fn echoed(execution: &Execution) -> Value {
    assert_eq!(execution.error, None);
    let response = execution.response.as_ref().expect("sem resposta");
    serde_json::from_slice(&response.body).unwrap()
}

fn get(path: &str) -> Request {
    Request {
        method: "GET".to_owned(),
        url: format!("{}{path}", echo_server()),
        ..Request::default()
    }
}

fn post(body: Body) -> Request {
    Request {
        method: "POST".to_owned(),
        body: Some(body),
        ..get("/corpo")
    }
}

fn upload(path: &str) -> Request {
    post(Body::Multipart {
        parts: vec![Part::File {
            name: "arquivo".to_owned(),
            path: path.to_owned(),
            content_type: None,
            disabled: false,
        }],
    })
}

fn error_of(execution: &Execution) -> &str {
    assert!(execution.response.is_none(), "não devia ter enviado");
    execution.error.as_deref().expect("sem erro")
}

#[tokio::test]
async fn raw_body_is_sent_with_its_content_type() {
    let mut case = Case::new(post(Body::Raw {
        content_type: "application/json".to_owned(),
        text: r#"{"nome":"{{nome}}"}"#.to_owned(),
    }));
    case.collection.manifest.variables = Variables::from([("nome".into(), "Ana".into())]);

    let echo = case.echo().await;

    assert_eq!(echo["body"], r#"{"nome":"Ana"}"#);
    assert_eq!(echo["headers"]["content-type"], "application/json");
}

#[tokio::test]
async fn form_body_is_urlencoded() {
    let off = Field {
        disabled: true,
        ..Field::new("fora", "1")
    };
    let mut case = Case::new(post(Body::Form {
        fields: vec![
            Field::new("nome", "Ana Lima"),
            Field::new("e", "a&b=c"),
            off,
        ],
    }));

    let echo = case.echo().await;

    assert_eq!(echo["body"], "nome=Ana+Lima&e=a%26b%3Dc");
    assert_eq!(
        echo["headers"]["content-type"],
        "application/x-www-form-urlencoded"
    );
}

#[tokio::test]
async fn multipart_sends_text_and_file() {
    let mut request = upload("fotos/ana.png");
    let Some(Body::Multipart { parts }) = &mut request.body else {
        unreachable!()
    };
    parts.push(Part::Text {
        name: "legenda".to_owned(),
        value: "perfil".to_owned(),
        disabled: false,
    });
    // Um Content-Type escrito à mão não pode apagar o limite do multipart.
    request.headers = vec![Field::new("Content-Type", "multipart/form-data")];
    let mut case = Case::new(request);
    fs::create_dir(case.root().join("fotos")).unwrap();
    fs::write(case.root().join("fotos/ana.png"), b"png de mentira").unwrap();

    let echo = case.echo().await;

    let content_type = echo["headers"]["content-type"].as_str().unwrap();
    assert!(content_type.starts_with("multipart/form-data; boundary="));
    let body = echo["body"].as_str().unwrap();
    assert!(body.contains("name=\"arquivo\"; filename=\"ana.png\"\r\nContent-Type: image/png"));
    assert!(body.contains("png de mentira"));
    assert!(body.contains("name=\"legenda\"\r\n\r\nperfil"));
}

#[tokio::test]
async fn basic_auth_is_sent() {
    let mut case = Case::new(Request {
        auth: Auth::Basic {
            username: "ana".to_owned(),
            password: "{{senha}}".to_owned(),
        },
        ..get("/auth")
    });
    case.collection.manifest.variables = Variables::from([("senha".into(), "123".into())]);

    assert_eq!(
        case.echo().await["headers"]["authorization"],
        "Basic YW5hOjEyMw=="
    );
}

#[tokio::test]
async fn bearer_auth_is_sent() {
    let mut case = Case::new(Request {
        auth: Auth::Bearer {
            token: "abc".to_owned(),
        },
        ..get("/auth")
    });

    assert_eq!(case.echo().await["headers"]["authorization"], "Bearer abc");
}

fn api_key(place: ApiKeyPlace) -> Request {
    Request {
        auth: Auth::ApiKey {
            name: "X-Chave".to_owned(),
            value: "k 1".to_owned(),
            place,
        },
        ..get("/auth")
    }
}

#[tokio::test]
async fn api_key_goes_in_a_header() {
    let mut case = Case::new(api_key(ApiKeyPlace::Header));

    assert_eq!(case.echo().await["headers"]["x-chave"], "k 1");
}

#[tokio::test]
async fn api_key_goes_in_the_query() {
    let mut case = Case::new(api_key(ApiKeyPlace::Query));

    assert_eq!(case.echo().await["query"], json!([["X-Chave", "k 1"]]));
}

#[tokio::test]
async fn auth_is_inherited_from_the_folder() {
    let mut case = Case::new(get("/auth"));
    let request = case.collection.children.remove(0);
    let Node::Request(mut request) = request else {
        unreachable!()
    };
    request.path = "pasta/a.yaml".to_owned();
    case.collection.manifest.auth = Auth::Bearer {
        token: "da-colecao".to_owned(),
    };
    case.collection.children = vec![Node::Folder(FolderNode {
        path: "pasta".to_owned(),
        lossy: false,
        folder: Folder {
            auth: Auth::Bearer {
                token: "da-pasta".to_owned(),
            },
            ..Folder::default()
        },
        children: vec![Node::Request(request)],
    })];

    let execution = execute_request(&case.collection, "pasta/a.yaml", &mut case.session).await;

    assert_eq!(
        echoed(&execution)["headers"]["authorization"],
        "Bearer da-pasta"
    );
}

#[tokio::test]
async fn header_written_by_hand_wins_over_auth() {
    let mut case = Case::new(Request {
        headers: vec![Field::new("authorization", "meu")],
        auth: Auth::Bearer {
            token: "abc".to_owned(),
        },
        ..get("/auth")
    });

    assert_eq!(case.echo().await["headers"]["authorization"], "meu");
}

#[tokio::test]
async fn binary_body_is_not_corrupted() {
    let mut case = Case::new(get("/binary?size=70000"));

    let response = case.send().await.response.expect("sem resposta");

    assert_eq!(response.body, sample_binary(70_000));
    assert!(!response.truncated);
}

#[tokio::test]
async fn body_over_5mb_is_truncated_with_real_size() {
    let size = BODY_LIMIT + 1234;
    let mut case = Case::new(get(&format!("/binary?size={size}")));

    let response = case.send().await.response.expect("sem resposta");

    assert!(response.truncated);
    assert_eq!(response.size_bytes, size as u64);
    assert_eq!(response.body, sample_binary(BODY_LIMIT));
    assert_eq!(response.body_file, None);
}

#[tokio::test]
async fn body_of_50mb_is_spooled_and_identical() {
    let size = 50 * 1024 * 1024;
    let mut case = Case::new(get(&format!("/binary?size={size}")));
    let spool = case.folder.path().join("respostas");
    case.session.spool_dir = Some(spool.clone());

    let execution = case.send().await;

    let response = execution.response.expect("sem resposta");
    assert!(response.truncated);
    assert_eq!(response.size_bytes, size as u64);
    assert_eq!(response.body.len(), BODY_LIMIT);
    let file = response.body_file.expect("sem arquivo");
    assert!(file.starts_with(&spool));
    assert!(
        fs::read(file).unwrap() == sample_binary(size),
        "bytes diferentes"
    );
    assert!(execution.logs.is_empty());
}

#[tokio::test]
async fn response_over_ceiling_has_no_file() {
    let size = BODY_LIMIT + 2 * 1024 * 1024;
    let settings = Settings {
        max_response_bytes: BODY_LIMIT as u64 + 1024 * 1024,
        ..Settings::default()
    };
    let mut case = Case::with_settings(get(&format!("/binary?size={size}")), settings);
    let spool = case.folder.path().join("respostas");
    case.session.spool_dir = Some(spool.clone());

    let execution = case.send().await;

    let response = execution.response.expect("sem resposta");
    assert!(response.truncated);
    assert_eq!(response.body_file, None);
    assert_eq!(response.size_bytes, size as u64);
    assert_eq!(fs::read_dir(&spool).unwrap().count(), 0);
    assert!(execution.logs[0].contains("teto"), "{:?}", execution.logs);
}

#[tokio::test]
async fn refused_dns_tls_timeout_are_classified() {
    // O eco sobe antes para a porta solta abaixo não virar a dele.
    let echo = echo_server();
    let free = listener().local_addr().unwrap();
    let refused = format!("conexão recusada: nada atende em {free}");
    let cases = [
        (format!("http://{free}/?token=segredo"), refused.as_str()),
        (
            "http://nao-existe.invalid/".to_owned(),
            "não consegui resolver o nome do servidor (DNS): nao-existe.invalid:80",
        ),
        (echo.replacen("http:", "https:", 1), "falha de TLS: "),
    ];
    for (url, message) in cases {
        let mut case = Case::new(Request { url, ..get("") });
        let execution = case.send().await;
        let error = error_of(&execution);
        assert!(error.starts_with(message), "esperava {message}: {error}");
        assert!(!error.contains("error sending request"), "{error}");
        assert!(!error.contains("os error"), "{error}");
    }

    let settings = Settings {
        timeout_ms: 100,
        ..Settings::default()
    };
    let mut case = Case::with_settings(get("/slow?ms=2000"), settings);
    let execution = case.send().await;
    let error = error_of(&execution);
    assert!(error.starts_with("tempo esgotado: 127.0.0.1:"), "{error}");
    assert!(error.ends_with(" não respondeu"), "{error}");
}

#[tokio::test]
async fn redirects_stop_at_the_limit() {
    let settings = Settings {
        max_redirects: 2,
        ..Settings::default()
    };
    let mut within = Case::with_settings(get("/redirect?n=2"), settings.clone());
    let mut beyond = Case::with_settings(get("/redirect?n=3"), settings);

    assert_eq!(within.send().await.response.unwrap().body, b"chegou");
    let execution = beyond.send().await;
    assert!(error_of(&execution).contains("redirecionamentos demais"));
}

#[tokio::test]
async fn response_tells_who_answered_and_where() {
    let mut case = Case::new(get("/redirect?n=1"));
    let execution = case.send().await;
    let response = execution.response.unwrap();

    assert_eq!(response.protocol, "HTTP/1.1");
    let address = response.remote_address.unwrap();
    assert!(address.starts_with("127.0.0.1:"));
    assert!(execution.request.url.ends_with("/redirect?n=1"));
    assert_eq!(response.final_url, format!("http://{address}/redirect?n=0"));
}

#[tokio::test]
async fn cookies_are_kept_in_the_session() {
    let mut case = Case::new(get("/cookie"));
    case.send().await;
    let Node::Request(node) = &mut case.collection.children[0] else {
        unreachable!()
    };
    node.request = get("/volta");

    assert_eq!(
        case.echo().await["headers"]["cookie"],
        "sessao=segredo-do-cookie"
    );
}

#[tokio::test]
async fn url_without_scheme_assumes_http() {
    let host = echo_server().replacen("http://127.0.0.1", "localhost", 1);
    // Uma URL dentro da query não é o esquema do endereço.
    for url in [
        format!("{host}/x"),
        format!("{host}/x?volta=http://a/b"),
        "{{host}}/x?redirect_uri=https://a/b".to_owned(),
        format!("  {host}/x"),
    ] {
        let mut case = Case::new(Request { url, ..get("") });
        case.collection.manifest.variables = Variables::from([("host".into(), host.clone())]);

        let execution = case.send().await;

        assert_eq!(echoed(&execution)["path"], "/x");
        assert!(execution.request.url.starts_with("http://localhost:"));
    }
}

/// Cria um arquivo ao lado da coleção, portanto fora dela.
fn outside_file(case: &Case) -> PathBuf {
    let path = case.folder.path().join("segredo.txt");
    fs::write(&path, "nao envie").unwrap();
    path.canonicalize().unwrap()
}

#[tokio::test]
async fn external_file_requires_permission() {
    let mut case = Case::new(upload("../segredo.txt"));
    let secret = outside_file(&case);

    let refused = case.send().await;

    assert!(error_of(&refused).contains("fora da coleção"));
    assert_eq!(refused.external_file.as_deref(), Some(secret.as_path()));

    case.session.allowed_files = vec![secret];
    assert!(
        case.echo().await["body"]
            .as_str()
            .unwrap()
            .contains("nao envie")
    );
}

#[tokio::test]
async fn external_file_from_variable_is_checked_after_interpolation() {
    let mut case = Case::new(upload("{{arquivo}}"));
    let secret = outside_file(&case);
    case.session.overrides =
        Variables::from([("arquivo".into(), secret.to_str().unwrap().to_owned())]);

    let execution = case.send().await;

    assert_eq!(execution.external_file, Some(secret));
    assert!(execution.response.is_none());
}

#[cfg(unix)]
#[tokio::test]
async fn symlink_to_outside_is_external() {
    let mut case = Case::new(upload("atalho.txt"));
    let secret = outside_file(&case);
    std::os::unix::fs::symlink(&secret, case.root().join("atalho.txt")).unwrap();

    let execution = case.send().await;

    assert_eq!(execution.external_file, Some(secret));
    assert!(execution.response.is_none());
}

#[cfg(unix)]
#[tokio::test]
async fn permission_is_for_the_canonical_path_only() {
    let mut case = Case::new(upload("atalho.txt"));
    let secret = outside_file(&case);
    let link = case.root().join("atalho.txt");
    std::os::unix::fs::symlink(&secret, &link).unwrap();
    case.session.allowed_files = vec![link, case.folder.path().join("colecao/../segredo.txt")];

    assert_eq!(case.send().await.external_file, Some(secret.clone()));

    case.session.allowed_files = vec![secret];
    let body = case.echo().await["body"].as_str().unwrap().to_owned();
    assert!(body.contains("filename=\"atalho.txt\""), "{body}");
}
