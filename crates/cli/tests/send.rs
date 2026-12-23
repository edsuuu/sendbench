use std::fs;
use std::path::Path;
use std::process::{Command, Output};

use sendbench_core::test_support::{echo_server, temp_dir};

const DEMO_REQUEST: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../examples/demo/eco/get.yaml"
);

fn send(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_sendbench"))
        .arg("send")
        .args(args)
        .env_remove("SENDBENCH_VAR_base")
        .output()
        .unwrap()
}

#[test]
fn send_prints_status_headers_and_body() {
    let base = format!("base={}", echo_server());
    let output = send(&[DEMO_REQUEST, "--env", "local", "--var", &base]);

    let stdout = String::from_utf8(output.stdout).unwrap();
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{stderr}");
    assert!(stdout.starts_with("200 OK"), "{stdout}");
    assert!(stdout.contains("content-type: application/json"));
    assert!(stdout.contains(r#""query":[["origem","demo"]]"#));
}

#[test]
fn send_reports_missing_variable_and_fails() {
    let output = send(&[DEMO_REQUEST]);

    assert_eq!(output.status.code(), Some(1));
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(stderr.contains("variáveis sem valor: base"), "{stderr}");
    assert!(output.stdout.is_empty());
}

/// Coleção com uma request só, para o que o exemplo do repositório não cobre.
fn collection_with(root: &Path, request: &str) -> String {
    fs::create_dir(root).unwrap();
    fs::write(root.join("sendbench.yaml"), "format: 1\nname: T\n").unwrap();
    let path = root.join("a.yaml");
    fs::write(&path, request).unwrap();
    path.to_str().unwrap().to_owned()
}

#[test]
fn set_cookie_is_masked_unless_show_secrets() {
    let folder = temp_dir();
    let request = format!("name: A\nmethod: GET\nurl: {}/cookie\n", echo_server());
    let file = collection_with(&folder.path().join("colecao"), &request);

    let masked = String::from_utf8(send(&[&file]).stdout).unwrap();
    let shown = String::from_utf8(send(&[&file, "--show-secrets"]).stdout).unwrap();

    assert!(masked.contains("set-cookie: ***"), "{masked}");
    assert!(!masked.contains("segredo-do-cookie"), "{masked}");
    assert!(shown.contains("sessao=segredo-do-cookie"), "{shown}");
}

#[test]
fn external_file_needs_flag() {
    let folder = temp_dir();
    fs::write(folder.path().join("segredo.txt"), "nao envie").unwrap();
    let request = format!(
        "name: A\nmethod: POST\nurl: {}/envio\nbody:\n  type: multipart\n  parts:\n  - type: file\n    name: f\n    path: ../segredo.txt\n",
        echo_server()
    );
    let file = collection_with(&folder.path().join("colecao"), &request);

    let refused = send(&[&file]);
    let allowed = send(&[&file, "--allow-external-files"]);

    let stderr = String::from_utf8(refused.stderr).unwrap();
    assert_eq!(refused.status.code(), Some(1));
    assert!(stderr.contains("fora da coleção"), "{stderr}");
    assert!(stderr.contains("--allow-external-files"), "{stderr}");
    assert!(refused.stdout.is_empty());
    assert!(allowed.status.success());
    let stdout = String::from_utf8(allowed.stdout).unwrap();
    assert!(stdout.contains("nao envie"), "{stdout}");
}

#[test]
fn send_shows_tests_and_logs_without_secrets() {
    let folder = temp_dir();
    let request = format!(
        "name: A\nmethod: GET\nurl: \"{}/eco/{{{{token}}}}\"\nafter: |\n  console.log(rq.variables.get('token'));\n  console.log(rq.request.url);\n  rq.test('status', () => rq.response.to.have.status(201));\n",
        echo_server()
    );
    let file = collection_with(&folder.path().join("colecao"), &request);

    let vars = ["--var", "de=da", "--var", "token=segredo-{{de}}-pessoa"];
    let output = send(&[&[file.as_str()][..], &vars].concat());

    let stderr = String::from_utf8(output.stderr).unwrap();
    assert_eq!(output.status.code(), Some(1), "{stderr}");
    assert!(stderr.contains("log     ***"), "{stderr}");
    assert!(stderr.contains("/eco/***"), "{stderr}");
    assert!(stderr.contains("falhou  status"), "{stderr}");
    assert!(output.stdout.starts_with(b"200 OK"));
}
