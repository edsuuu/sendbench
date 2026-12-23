//! O JSON que a tela recebe é o mesmo que os testes dela usam. Para regravar:
//! `UPDATE_IPC_FIXTURES=1 cargo test -p sendbench-app --test ipc_contract`.

use std::path::PathBuf;

use sendbench_app_lib::commands::collection::OpenedCollection;
use sendbench_app_lib::commands::import::ImportPreview;
use sendbench_app_lib::commands::mock::MockHitEvent;
use sendbench_app_lib::commands::request::CurlCopy;
use sendbench_app_lib::commands::run::{RunError, RunProgress};
use sendbench_core::execute::{RunRefused, RunSummary};
use sendbench_core::import::{Report, Source, Warning};
use sendbench_core::mock::MockHit;
use sendbench_core::model::{
    ApiKeyPlace, Auth, Body, Collection, Environment, Example, Execution, Field, Folder,
    FolderNode, HttpResponse, Manifest, Node, NodeContent, Part, Problem, Request, RequestNode,
    ResolvedRequest, Settings, TestResult, Variables,
};
use sendbench_core::store::{Reformat, Written};
use serde::Serialize;
use serde_json::{Value, json};

fn check(name: &str, value: &impl Serialize) {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../src/fixtures/ipc")
        .join(name);
    let actual = serde_json::to_string_pretty(value).unwrap() + "\n";
    if std::env::var_os("UPDATE_IPC_FIXTURES").is_some() {
        std::fs::write(&path, &actual).unwrap();
    }
    let expected = std::fs::read_to_string(&path).unwrap();
    assert_eq!(actual, expected.replace("\r\n", "\n"), "{name}");
}

fn opened_collection() -> OpenedCollection {
    let request = Request {
        name: "Eco".to_owned(),
        seq: 1,
        method: "GET".to_owned(),
        url: "{{base}}/eco".to_owned(),
        query: vec![Field::new("origem", "demo")],
        headers: vec![Field::new("Accept", "application/json")],
        ..Request::default()
    };
    OpenedCollection {
        collection_id: 0,
        collection: Collection {
            manifest: Manifest {
                name: "Demo".to_owned(),
                ..Manifest::default()
            },
            children: vec![Node::Folder(FolderNode {
                path: "eco".to_owned(),
                lossy: false,
                folder: Folder {
                    name: "eco".to_owned(),
                    ..Folder::default()
                },
                children: vec![Node::Request(RequestNode {
                    path: "eco/get.yaml".to_owned(),
                    lossy: false,
                    request,
                })],
            })],
            environments: vec![Environment {
                name: "local".to_owned(),
                variables: Variables::from([("base".into(), "http://127.0.0.1:4010".into())]),
                ..Environment::default()
            }],
            problems: vec![Problem {
                path: "eco/quebrada.yaml".to_owned(),
                line: Some(3),
                message: "unexpected end of flow sequence".to_owned(),
            }],
            ..Collection::default()
        },
    }
}

fn request_node(path: &str, lossy: bool, request: Request) -> Node {
    Node::Request(RequestNode {
        path: path.to_owned(),
        lossy,
        request,
    })
}

fn create_user() -> Request {
    Request {
        name: "Criar usuário".to_owned(),
        seq: 1,
        method: "POST".to_owned(),
        url: "{{base}}/usuarios".to_owned(),
        headers: vec![Field {
            disabled: true,
            ..Field::new("X-Teste", "1")
        }],
        body: Some(Body::Raw {
            content_type: "application/json".to_owned(),
            text: "{ \"nome\": \"Ana\" }\n".to_owned(),
        }),
        before: "rq.variables.set('id', 1);\n".to_owned(),
        after: "rq.test('criou', () => rq.expect(rq.response.status).to.equal(201));\n".to_owned(),
        examples: vec![Example {
            name: "criado".to_owned(),
            status: 201,
            headers: vec![Field::new("Content-Type", "application/json")],
            body: "{ \"id\": 1 }\n".to_owned(),
        }],
        ..Request::default()
    }
}

/// Resposta de `reload_collection` com cada campo que o formato tem.
fn full_collection() -> Collection {
    let photo = Request {
        name: "Enviar foto".to_owned(),
        seq: 2,
        method: "PUT".to_owned(),
        url: "{{base}}/usuarios/1/foto".to_owned(),
        auth: Auth::ApiKey {
            name: "X-Chave".to_owned(),
            value: "{{chave}}".to_owned(),
            place: ApiKeyPlace::Header,
        },
        body: Some(Body::Multipart {
            parts: vec![
                Part::Text {
                    name: "legenda".to_owned(),
                    value: "perfil".to_owned(),
                    disabled: false,
                },
                Part::File {
                    name: "foto".to_owned(),
                    path: "fotos/ana.png".to_owned(),
                    content_type: Some("image/png".to_owned()),
                    disabled: false,
                },
            ],
        }),
        ..Request::default()
    };
    let login = Request {
        name: "Entrar".to_owned(),
        method: "POST".to_owned(),
        url: "{{base}}/entrar".to_owned(),
        auth: Auth::None,
        body: Some(Body::Form {
            fields: vec![Field::new("usuario", "ana")],
        }),
        ..Request::default()
    };
    Collection {
        manifest: Manifest {
            name: "Usuários".to_owned(),
            variables: Variables::from([("versao".into(), "v1".into())]),
            auth: Auth::Bearer {
                token: "{{token}}".to_owned(),
            },
            settings: Settings {
                verify_tls: false,
                ..Settings::default()
            },
            ..Manifest::default()
        },
        children: vec![
            request_node("entrar.yaml", true, login),
            Node::Folder(FolderNode {
                path: "usuarios".to_owned(),
                lossy: false,
                folder: Folder {
                    name: "Usuários".to_owned(),
                    seq: 1,
                    auth: Auth::Basic {
                        username: "ana".to_owned(),
                        password: "{{senha}}".to_owned(),
                    },
                    ..Folder::default()
                },
                children: vec![
                    request_node("usuarios/criar-usuario.yaml", false, create_user()),
                    request_node("usuarios/enviar-foto.yaml", false, photo),
                ],
            }),
        ],
        environments: vec![Environment {
            name: "local".to_owned(),
            variables: Variables::from([("base".into(), "http://127.0.0.1:4010".into())]),
            local_variables: Variables::from([("token".into(), "exemplo".into())]),
            lossy: true,
            local_lossy: false,
        }],
        ..Collection::default()
    }
}

/// Coleção de um formato mais novo, com um arquivo que não abriu.
fn collection_with_problems() -> Collection {
    let request = Request {
        name: "Eco".to_owned(),
        method: "GET".to_owned(),
        url: "{{base}}/eco".to_owned(),
        ..Request::default()
    };
    Collection {
        manifest: Manifest {
            format: 2,
            name: "Do futuro".to_owned(),
            ..Manifest::default()
        },
        read_only: true,
        children: vec![request_node("eco.yaml", false, request)],
        problems: vec![
            Problem {
                path: "quebrada.yaml".to_owned(),
                line: Some(3),
                message: "unexpected end of flow sequence".to_owned(),
            },
            Problem {
                path: "sem-permissao.yaml".to_owned(),
                line: None,
                message: "Permission denied (os error 13)".to_owned(),
            },
        ],
        ..Collection::default()
    }
}

/// O que a tela manda e o que recebe de volta.
fn write_node() -> Value {
    json!({
        "arguments": {
            "collection_id": 0,
            "rel_path": "usuarios/criar-usuario.yaml",
            "node": NodeContent::Request(create_user()),
            "reformat": Reformat::Refuse,
        },
        "result": Written::Saved,
    })
}

fn execution() -> Execution {
    let body = br#"{"method":"GET","path":"/eco"}"#;
    Execution {
        path: "eco/get.yaml".to_owned(),
        name: "Eco".to_owned(),
        request: ResolvedRequest {
            method: "GET".to_owned(),
            url: "http://127.0.0.1:4010/eco?origem=demo".to_owned(),
            headers: vec![Field::new("Accept", "application/json")],
            body: None,
        },
        response: Some(HttpResponse {
            status: 200,
            status_text: "OK".to_owned(),
            headers: vec![Field::new("content-type", "application/json")],
            body: body.to_vec(),
            truncated: false,
            body_file: None,
            elapsed_ms: 12,
            size_bytes: body.len() as u64,
            spool_failure: None,
            protocol: "HTTP/1.1".to_owned(),
            remote_address: Some("127.0.0.1:4010".to_owned()),
            final_url: "http://127.0.0.1:4010/eco?origem=demo".to_owned(),
        }),
        tests: Vec::new(),
        logs: Vec::new(),
        error: None,
        external_file: None,
    }
}

/// Corpo maior que a memória: a tela mostra o começo e oferece salvar.
fn truncated_execution() -> Execution {
    let mut execution = execution();
    if let Some(response) = &mut execution.response {
        response.truncated = true;
        response.body_file = Some(PathBuf::from("/cache/respostas/.tmpAb12Cd"));
        response.size_bytes = 52_428_800;
    }
    execution
}

/// Não saiu: a tela mostra o caminho e reenvia com ele em `allowed_files`.
fn external_file_execution() -> Execution {
    Execution {
        response: None,
        error: Some("o arquivo /fora/foto.png está fora da coleção".to_owned()),
        external_file: Some(PathBuf::from("/fora/foto.png")),
        ..execution()
    }
}

/// Os eventos `run-progress` de uma execução e o que o comando devolve no fim.
fn run_progress() -> Value {
    let test = |name: &str, message: Option<&str>| TestResult {
        name: name.to_owned(),
        passed: message.is_none(),
        message: message.map(str::to_owned),
    };
    let passed = Execution {
        tests: vec![test("status 200", None)],
        ..execution()
    };
    let failed = Execution {
        path: "usuarios/criar-usuario.yaml".to_owned(),
        name: "Criar usuário".to_owned(),
        tests: vec![
            test("respondeu", None),
            test("criou", Some("status: expected 200 to equal 201")),
        ],
        logs: vec!["criando ana".to_owned()],
        ..execution()
    };
    let unsent = Execution {
        path: "usuarios/enviar-foto.yaml".to_owned(),
        name: "Enviar foto".to_owned(),
        ..external_file_execution()
    };
    let events = [passed, failed, unsent];
    json!({
        "events": events.map(|execution| RunProgress::new(0, &execution)),
        "result": RunSummary {
            requests: 3,
            executed: 3,
            failed: 2,
            tests: 3,
            tests_failed: 1,
        },
    })
}

fn import_preview() -> ImportPreview {
    let warning = |item: &str, message: &str| Warning {
        item: item.to_owned(),
        message: message.to_owned(),
    };
    ImportPreview {
        import_id: 1,
        report: Report {
            source: Source::Postman,
            name: "Loja".to_owned(),
            folders: 1,
            requests: 3,
            environments: vec!["local".to_owned()],
            examples: 2,
            scripts: 2,
            warnings: vec![
                warning("Usuários / Criar", "a autenticação oauth2 não é importada"),
                warning("Local", "a variável desligada \"antiga\" não foi importada"),
            ],
        },
    }
}

#[test]
fn fixtures_match_serialization() {
    check("open_collection.json", &opened_collection());
    check("collection.json", &full_collection());
    check("collection_with_problems.json", &collection_with_problems());
    check("write_node.json", &write_node());
    check("send_request.json", &execution());
    check("send_request_truncated.json", &truncated_execution());
    check(
        "send_request_external_file.json",
        &external_file_execution(),
    );
    check("run_progress.json", &run_progress());
    check("import_preview.json", &import_preview());
    let hit = MockHit {
        method: "GET".to_owned(),
        path: "/usuarios".to_owned(),
        status: 200,
    };
    check("mock_hit.json", &MockHitEvent::new(0, hit));
    let refused = RunRefused {
        reasons: vec![
            "usuarios/quebrada.yaml, linha 3: unexpected end of flow sequence".to_owned(),
            "o ambiente \"prod\" não existe".to_owned(),
        ],
    };
    check(
        "run_refused.json",
        &[
            RunError::from(refused),
            RunError::Failed("envio cancelado".to_owned()),
        ],
    );
    check(
        "copy_as_curl.json",
        &[
            CurlCopy::Command("curl --globoff \\\n  --url 'http://127.0.0.1:4010/eco'".to_owned()),
            CurlCopy::ExternalFile(PathBuf::from("/fora/foto.png")),
        ],
    );
}

#[test]
fn screen_content_is_read_back_the_same() {
    let sent = write_node()["arguments"]["node"].take();
    let node: NodeContent = serde_json::from_value(sent).unwrap();
    assert_eq!(node, NodeContent::Request(create_user()));

    let extra = json!({ "request": { "name": "A", "method": "GET", "url": "", "extra": 1 } });
    assert!(serde_json::from_value::<NodeContent>(extra).is_err());
}
