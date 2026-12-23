//! O comando gerado, colado num shell, faz o mesmo pedido que o envio.
#![cfg(unix)]

use std::fs;
use std::path::Path;
use std::process::Command;

use sendbench_core::curl::{CurlError, to_curl};
use sendbench_core::execute::{Session, resolve_request};
use sendbench_core::http::{SendOptions, build_client, send, with_checked_files};
use sendbench_core::model::{
    ApiKeyPlace, Auth, Body, Collection, Field, Node, Part, Request, RequestNode, ResolvedRequest,
    Settings,
};
use sendbench_core::test_support::{echo_server, temp_dir};
use serde_json::{Value, json};

/// Cola o comando nos shells que a pessoa usa e devolve o que o eco recebeu.
fn paste(command: &str, home: &Path) -> Value {
    let mut echoes = Vec::new();
    for shell in ["bash", "zsh"] {
        let output = Command::new(shell)
            .arg("-c")
            .arg(format!("{command} --silent --show-error"))
            .env("HOME", home)
            .env_remove("http_proxy")
            .current_dir(home)
            .output();
        let output = match output {
            Ok(output) => output,
            // Nem todo Linux tem zsh.
            Err(_) if shell == "zsh" => continue,
            Err(error) => panic!("{shell}: {error}"),
        };
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(output.status.success(), "{stderr}\n{command}");
        echoes.push(comparable(serde_json::from_slice(&output.stdout).unwrap()));
    }
    let first = echoes.swap_remove(0);
    for other in echoes {
        assert_eq!(first, other, "bash e zsh divergiram");
    }
    first
}

/// Tira o que muda de um cliente para outro sem mudar o pedido.
fn comparable(mut echo: Value) -> Value {
    let headers = echo["headers"].as_object_mut().unwrap();
    for name in ["host", "user-agent", "content-length"] {
        headers.remove(name);
    }
    let boundary = headers
        .get("content-type")
        .and_then(Value::as_str)
        .and_then(|value| value.split_once("boundary="))
        .map(|(_, boundary)| boundary.to_owned());
    if let Some(boundary) = boundary {
        let body = echo["body"].as_str().unwrap().replace(&boundary, "LIMITE");
        echo["headers"]["content-type"] = json!("multipart");
        echo["body"] = json!(body);
        echo["body_base64"] = Value::Null;
    }
    echo
}

fn url() -> String {
    format!("{}/curl", echo_server())
}

/// Envia pelo sendbench e pelo comando copiado; os dois têm de chegar iguais.
async fn assert_reproduces(request: Request) -> Value {
    let folder = temp_dir();
    let root = folder.path().join("colecao");
    fs::create_dir(&root).unwrap();
    fs::write(root.join("nota com espaço.txt"), "linha 1\nlinha 2\n").unwrap();
    let collection = Collection {
        root: root.clone(),
        children: vec![Node::Request(RequestNode {
            path: "a.yaml".to_owned(),
            lossy: false,
            request,
        })],
        ..Collection::default()
    };
    let settings = Settings::default();
    let client = build_client(&settings).unwrap();
    let session = Session::new(client.clone());
    let resolved = resolve_request(&collection, "a.yaml", &session).unwrap();
    let options = SendOptions {
        root,
        ..SendOptions::default()
    };

    let response = send(&resolved, &settings, &options, &client).await.unwrap();
    let sent = comparable(serde_json::from_slice(&response.body).unwrap());
    let command = to_curl(&with_checked_files(&resolved, &options).unwrap()).unwrap();
    let pasted = paste(&command, folder.path());

    assert_eq!(sent, pasted, "{command}");
    pasted
}

fn request(method: &str, body: Option<Body>) -> Request {
    Request {
        method: method.to_owned(),
        url: url(),
        body,
        ..Request::default()
    }
}

fn raw(content_type: &str, text: &str) -> Option<Body> {
    Some(Body::Raw {
        content_type: content_type.to_owned(),
        text: text.to_owned(),
    })
}

#[tokio::test]
async fn generated_curl_reproduces_request() {
    let json_body = request("POST", raw("application/json", r#"{"nome":"Ana"}"#));
    let untyped = request("PUT", raw("", "cru"));
    let form = request(
        "POST",
        Some(Body::Form {
            fields: vec![Field::new("nome", "Ana Lima"), Field::new("e", "a&b=c")],
        }),
    );
    let multipart = request(
        "POST",
        Some(Body::Multipart {
            parts: vec![
                Part::Text {
                    name: "legenda".to_owned(),
                    value: "um; dois".to_owned(),
                    disabled: false,
                },
                Part::File {
                    name: "anexo".to_owned(),
                    path: "nota com espaço.txt".to_owned(),
                    content_type: None,
                    disabled: false,
                },
            ],
        }),
    );
    let auth = Request {
        auth: Auth::Basic {
            username: "ana".to_owned(),
            password: "s'nha".to_owned(),
        },
        query: vec![Field::new("q", "a b&c"), Field::new("lista[]", "1")],
        headers: vec![Field::new("X-Teste", "um: dois")],
        ..request("GET", None)
    };
    let key = Request {
        auth: Auth::ApiKey {
            name: "chave".to_owned(),
            value: "{a,b}".to_owned(),
            place: ApiKeyPlace::Query,
        },
        ..request("DELETE", None)
    };

    for case in [json_body, untyped, form, multipart, auth, key] {
        assert_reproduces(case).await;
    }
}

#[tokio::test]
async fn body_starting_with_at_is_sent_as_text() {
    let echo = assert_reproduces(request("POST", raw("text/plain", "@/etc/hosts"))).await;

    assert_eq!(echo["body"], "@/etc/hosts");
}

#[tokio::test]
async fn form_text_starting_with_at_is_sent_as_text() {
    let fields = vec![Field::new("a", "@/etc/hosts")];
    let echo = assert_reproduces(request("POST", Some(Body::Form { fields }))).await;
    assert_eq!(echo["body"], "a=%40%2Fetc%2Fhosts");

    let parts = ["@/etc/hosts", "</etc/hosts"].map(|value| Part::Text {
        name: "a".to_owned(),
        value: value.to_owned(),
        disabled: false,
    });
    let body = Body::Multipart {
        parts: parts.to_vec(),
    };
    let echo = assert_reproduces(request("POST", Some(body))).await;
    let body = echo["body"].as_str().unwrap();
    assert!(body.contains("@/etc/hosts") && body.contains("</etc/hosts"));
}

#[tokio::test]
async fn single_quote_newline_and_brackets_survive() {
    let text = "it's\n'aspas' \"duplas\" $HOME `id` \\n [x] {y} !";
    let request = Request {
        url: format!("{}/a[1]{{2}}", echo_server()),
        headers: vec![Field::new("X-Aspas", "it's $(id)")],
        ..request("POST", raw("text/plain", text))
    };

    let echo = assert_reproduces(request).await;

    assert_eq!(echo["body"], text);
}

/// O terminal obedece a um Ctrl+C ou Esc cru antes de o shell ver as aspas, e o texto seguinte
/// rodaria como comando. O byte tem de chegar ao servidor sem aparecer no que a pessoa cola.
#[tokio::test]
async fn control_characters_are_written_out_and_reach_the_server() {
    let text = "a\x03\ntouch x\x1b[201~\x15\r\n\u{9b}\u{7f}0'fim";
    let echo = assert_reproduces(request("POST", raw("text/plain", text))).await;
    assert_eq!(echo["body"], text);

    let parts = vec![Part::Text {
        name: "campo".to_owned(),
        value: text.to_owned(),
        disabled: false,
    }];
    assert_reproduces(request("POST", Some(Body::Multipart { parts }))).await;

    let mut hostile = resolved(vec![]);
    hostile.url.push_str("\x03\ntouch x");
    hostile.body = raw("text/plain", text);
    let command = to_curl(&hostile).unwrap();
    let raw_control = command.find(|c: char| c.is_control() && c != '\n' && c != '\t');
    assert_eq!(raw_control, None, "{command:?}");
}

#[tokio::test]
async fn empty_header_value_is_reproduced() {
    let request = Request {
        headers: vec![Field::new("X-Vazio", "")],
        ..request("GET", None)
    };

    let echo = assert_reproduces(request).await;

    assert_eq!(echo["headers"]["x-vazio"], "");
}

fn resolved(headers: Vec<Field>) -> ResolvedRequest {
    ResolvedRequest {
        method: "GET".to_owned(),
        url: "http://127.0.0.1:4010/".to_owned(),
        headers,
        body: None,
    }
}

#[test]
fn header_name_starting_with_at_is_refused() {
    for name in ["@/etc/hosts", "a b", "a:b", ""] {
        let result = to_curl(&resolved(vec![Field::new(name, "x")]));
        assert!(matches!(result, Err(CurlError::HeaderName(_))), "{name}");
    }
}

#[test]
fn what_a_shell_command_cannot_carry_is_refused() {
    let newline = vec![Field::new("a", "1\r\nb: 2")];
    assert!(to_curl(&resolved(newline)).is_err());

    let nul = ResolvedRequest {
        body: raw("text/plain", "a\0b"),
        ..resolved(Vec::new())
    };
    assert!(to_curl(&nul).is_err());

    let file = ResolvedRequest {
        url: "file:///etc/hosts".to_owned(),
        ..resolved(Vec::new())
    };
    assert!(to_curl(&file).is_err());
}

fn with_file_type(content_type: &str) -> ResolvedRequest {
    let part = Part::File {
        name: "f".to_owned(),
        path: "/x".to_owned(),
        content_type: Some(content_type.to_owned()),
        disabled: false,
    };
    ResolvedRequest {
        method: "POST".to_owned(),
        body: Some(Body::Multipart { parts: vec![part] }),
        ..resolved(Vec::new())
    }
}

#[test]
fn file_content_type_cannot_make_curl_read_another_file() {
    // O `-F` lê `;headers=@arquivo` e `,outro-arquivo` depois do tipo.
    for content_type in [
        "text/plain;headers=@/etc/hosts",
        "text/plain;headers=\"@/etc/hosts\"",
        "text/plain,/etc/hosts",
        "text/plain; charset=utf-8,/etc/hosts",
        "text/plain\n",
        "semsubtipo",
    ] {
        assert!(
            to_curl(&with_file_type(content_type)).is_err(),
            "{content_type}"
        );
    }
    for content_type in ["image/svg+xml", "text/plain; charset=utf-8"] {
        assert!(
            to_curl(&with_file_type(content_type)).is_ok(),
            "{content_type}"
        );
    }
}

#[tokio::test]
async fn file_content_type_with_charset_is_reproduced() {
    let part = Part::File {
        name: "f".to_owned(),
        path: "nota com espaço.txt".to_owned(),
        content_type: Some("text/plain; charset=utf-8".to_owned()),
        disabled: false,
    };
    let body = Body::Multipart { parts: vec![part] };

    assert_reproduces(request("POST", Some(body))).await;
}

#[test]
fn method_and_content_type_out_of_the_grammar_are_refused() {
    let method = ResolvedRequest {
        method: "GET /".to_owned(),
        ..resolved(Vec::new())
    };
    assert!(to_curl(&method).is_err());

    let body = ResolvedRequest {
        body: raw("text/plain\r\nX-Outro: 1", "a"),
        ..resolved(Vec::new())
    };
    assert!(to_curl(&body).is_err());
}
