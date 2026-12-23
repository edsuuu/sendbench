//! `sendbench run`: código de saída e o que os relatórios não mostram.

use std::fs;
use std::path::Path;
use std::process::{Command, Output};

use sendbench_core::test_support::{echo_hits, echo_server, temp_dir};
use serde_json::Value;
use tempfile::TempDir;

/// `{eco}` nos arquivos vira o endereço do eco.
fn collection(files: &[(&str, &str)]) -> TempDir {
    let dir = temp_dir();
    fs::write(dir.path().join("sendbench.yaml"), "format: 1\nname: T\n").unwrap();
    for (path, content) in files {
        let path = dir.path().join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, content.replace("{eco}", echo_server())).unwrap();
    }
    dir
}

fn command(root: &Path, args: &[&str]) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_sendbench"));
    command.arg("run").arg(root).args(args);
    command
}

fn run(root: &Path, args: &[&str]) -> Output {
    command(root, args).output().unwrap()
}

fn stdout(output: &Output) -> String {
    String::from_utf8(output.stdout.clone()).unwrap()
}

fn stderr(output: &Output) -> String {
    String::from_utf8(output.stderr.clone()).unwrap()
}

/// Uma request com um teste do status.
fn request(path: &str, expected: u16) -> String {
    format!(
        "name: A\nmethod: GET\nurl: \"{{eco}}/{path}\"\nafter: |\n  rq.test('status', () => rq.response.to.have.status({expected}));\n"
    )
}

/// Saída 2, motivo na saída de erro, nada na saída padrão e nada enviado.
fn assert_refused(output: &Output, path: &str, reason: &str) {
    let stderr = stderr(output);
    assert_eq!(output.status.code(), Some(2), "{stderr}");
    assert!(stderr.contains(reason), "{stderr}");
    assert!(output.stdout.is_empty());
    assert_eq!(echo_hits(path), 0);
}

#[test]
fn exit_0_when_all_pass() {
    let dir = collection(&[
        ("a.yaml", &request("um", 200)),
        ("p/b.yaml", &request("dois", 200)),
    ]);
    let output = run(dir.path(), &[]);
    let stdout = stdout(&output);
    assert_eq!(output.status.code(), Some(0), "{stdout}{}", stderr(&output));
    assert!(stdout.contains("p/b.yaml"), "{stdout}");
    assert!(stdout.contains("passou  status"), "{stdout}");
    assert!(stdout.contains("requests: 2"), "{stdout}");
}

#[test]
fn exit_1_when_a_test_fails() {
    let dir = collection(&[
        ("a.yaml", &request("falha", 201)),
        ("b.yaml", &request("segue", 200)),
    ]);
    let output = run(dir.path(), &[]);
    let stdout = stdout(&output);
    assert_eq!(output.status.code(), Some(1));
    assert!(stdout.contains("falhou  status"), "{stdout}");
    assert!(stdout.contains("expected 200 to equal 201"), "{stdout}");
    assert_eq!(echo_hits("/segue"), 1);
}

#[test]
fn exit_1_when_a_request_has_an_error() {
    let dir = collection(&[("a.yaml", "name: A\nmethod: GET\nurl: \"{{falta}}/x\"\n")]);
    let output = run(dir.path(), &[]);
    assert_eq!(output.status.code(), Some(1));
    assert!(stdout(&output).contains("variáveis sem valor: falta"));
}

#[test]
fn bail_stops_at_the_first_failure() {
    let dir = collection(&[
        ("a.yaml", &request("para", 201)),
        ("b.yaml", &request("nao-chega", 200)),
    ]);
    let output = run(dir.path(), &["--bail"]);
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(echo_hits("/nao-chega"), 0);
    let stdout = stdout(&output);
    assert!(stdout.contains("não rodaram: 1"), "{stdout}");
}

#[test]
fn folder_limits_the_run() {
    let dir = collection(&[
        ("a.yaml", &request("fora", 200)),
        ("p/b.yaml", &request("dentro", 200)),
    ]);
    let output = run(dir.path(), &["--folder", "p/"]);
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert_eq!((echo_hits("/fora"), echo_hits("/dentro")), (0, 1));
}

#[test]
fn exit_2_when_one_request_file_is_invalid() {
    let conflict = "<<<<<<< HEAD\nname: A\n=======\nname: B\n>>>>>>> outra\n";
    let dir = collection(&[("a.yaml", &request("conflito", 200)), ("b.yaml", conflict)]);
    for reporter in ["text", "json"] {
        let output = run(dir.path(), &["--reporter", reporter]);
        assert_refused(&output, "/conflito", "b.yaml");
    }
}

#[cfg(unix)]
#[test]
fn unprotected_local_file_is_reported_and_the_run_goes_on() {
    let dir = collection(&[
        ("a.yaml", &request("sem-gitignore", 200)),
        ("environments/dev.local.yaml", "variables:\n  a: b\n"),
    ]);
    std::os::unix::fs::symlink("nada", dir.path().join(".gitignore")).unwrap();
    let ran = run(dir.path(), &["--env", "dev"]);
    assert_eq!(ran.status.code(), Some(0), "{}", stderr(&ran));
    let request = dir.path().join("a.yaml");
    let mut send = Command::new(env!("CARGO_BIN_EXE_sendbench"));
    let sent = send.arg("send").arg(request).output().unwrap();
    for output in [ran, sent] {
        let stderr = stderr(&output);
        assert!(stderr.contains("aviso: .gitignore"), "{stderr}");
    }
}

#[test]
fn exit_2_on_unknown_folder_or_env() {
    let dir = collection(&[("a.yaml", &request("desconhecido", 200))]);
    let output = run(dir.path(), &["--folder", "nada", "--env", "prod"]);
    assert_refused(&output, "/desconhecido", "a pasta \"nada\" não existe");
    assert_refused(&output, "/desconhecido", "o ambiente \"prod\" não existe");
}

#[test]
fn exit_2_when_nothing_runs() {
    let dir = collection(&[("vazia/folder.yaml", "name: Vazia\n")]);
    for args in [&[][..], &["--folder", "vazia"]] {
        assert_refused(&run(dir.path(), args), "/", "nenhuma request");
    }
    let output = run(&dir.path().join("vazia"), &[]);
    assert_refused(&output, "/", "sendbench.yaml");
}

#[test]
fn exit_2_on_newer_format() {
    let dir = collection(&[
        ("sendbench.yaml", "format: 2\nname: T\nnovidade: 1\n"),
        ("a.yaml", &request("futuro", 200)),
    ]);
    assert_refused(&run(dir.path(), &[]), "/futuro", "formato 2");
}

#[test]
fn json_reporter_is_valid_json() {
    let dir = collection(&[
        ("a.yaml", &request("json-a", 200)),
        ("b.yaml", &request("json-b", 500)),
    ]);
    let output = run(dir.path(), &["--reporter", "json"]);
    let report: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(report["summary"]["requests"], 2);
    assert_eq!(report["summary"]["failed"], 1);
    let first = &report["requests"][0];
    assert_eq!(first["path"], "a.yaml");
    assert_eq!(first["method"], "GET");
    assert_eq!(first["status"], 200);
    assert_eq!(first["tests"][0]["passed"], true);
    assert_eq!(report["requests"][1]["passed"], false);
}

#[test]
fn reporter_has_no_headers_or_bodies() {
    let request = "name: A\nmethod: POST\nurl: \"{eco}/cookie?aberto=valor-da-query#fragmento-longo\"\nheaders:\n- name: X-Marca\n  value: valor-do-header\nauth:\n  type: basic\n  username: ana\n  password: senha-literal\nbody:\n  type: raw\n  content_type: text/plain\n  text: corpo-enviado\nafter: |\n  console.log(rq.request.headers.get('authorization'));\n  console.log(rq.response.headers.get('set-cookie'));\n  console.log('cookie', rq.response.headers.get('set-cookie').split(/[=;]/)[1]);\n";
    let request = request.replace("method: POST", "method: GET");
    let dir = collection(&[("a.yaml", &request)]);
    for reporter in ["text", "json"] {
        let output = run(dir.path(), &["--reporter", reporter]);
        let shown = stdout(&output) + &stderr(&output);
        assert_eq!(output.status.code(), Some(0), "{shown}");
        let hidden = [
            "valor-da-query",
            "fragmento-longo",
            "valor-do-header",
            "X-Marca",
            "corpo-enviado",
            "content-type",
            // "ana:senha-literal" em base64.
            "YW5hOnNlbmhhLWxpdGVyYWw",
            "segredo-do-cookie",
        ];
        for text in hidden {
            assert!(!shown.contains(text), "{text} em {shown}");
        }
        assert!(shown.contains("/cookie?aberto=***#***"), "{shown}");
    }
}

#[test]
fn reporter_hides_local_values() {
    let request = "name: A\nmethod: GET\nurl: \"{eco}/{{chave}}\"\nafter: |\n  console.log('a chave é', rq.environment.get('chave'));\n  rq.test(rq.environment.get('chave'), () => rq.expect(rq.environment.get('chave')).to.equal('x'));\n";
    let dir = collection(&[
        ("a.yaml", request),
        ("environments/dev.yaml", "variables: {}\n"),
        (
            "environments/dev.local.yaml",
            "variables:\n  chave: segredo local/com 'aspas'\n",
        ),
    ]);
    for reporter in ["text", "json"] {
        let output = run(dir.path(), &["--env", "dev", "--reporter", reporter]);
        let shown = stdout(&output) + &stderr(&output);
        assert_eq!(output.status.code(), Some(1), "{shown}");
        assert!(!shown.contains("segredo"), "{shown}");
        assert!(shown.contains("a chave é ***"), "{shown}");
        assert!(shown.contains("expected '***' to equal 'x'"), "{shown}");
    }
}

const LOGIN: &str = r#"name: Login
seq: 1
method: POST
url: "{eco}/login?senha={{senha}}"
headers:
- name: X-Token
  value: "{{token}}"
body:
  type: raw
  content_type: application/json
  text: '{"token":"token-do-login-com-mais-de-quarenta-caracteres"}'
after: |
  const { token } = JSON.parse(rq.response.json().body);
  rq.collectionVariables.set('sessao', token);
  console.log(token);
  console.log({ token }, rq.variables.get('senha'), rq.variables.get('token'));
  rq.test('token ' + token, () => rq.expect(token).to.equal('outro'));
"#;

const USES_TOKEN: &str = r#"name: Uso
seq: 2
method: GET
url: "{eco}/uso?t={{sessao}}"
after: |
  console.log(rq.request.url);
  rq.collectionVariables.set('sessao', 'trocada');
  throw new Error('falhou com ' + rq.request.url + ' e ' + rq.variables.get('senha'));
"#;

const AFTER_REPLACED: &str = r#"name: Depois
seq: 3
method: GET
url: "http://127.0.0.1:1/{{token}}"
before: |
  console.log('token-do-login-com-mais-de-quarenta-caracteres');
"#;

#[test]
fn reporter_hides_var_and_runtime_values() {
    let dir = collection(&[
        ("a.yaml", LOGIN),
        ("b.yaml", USES_TOKEN),
        ("c.yaml", AFTER_REPLACED),
    ]);
    for reporter in ["text", "json"] {
        let args = ["--var", "senha=da linha&de comando", "--reporter", reporter];
        let output = command(dir.path(), &args)
            .env("SENDBENCH_VAR_token", "vem-do-ambiente")
            .output()
            .unwrap();
        let shown = stdout(&output) + &stderr(&output);
        assert_eq!(output.status.code(), Some(1), "{shown}");
        let secrets = [
            "da linha",
            "da+linha",
            "da%20linha",
            "vem-do",
            "token-do",
            "quarenta",
        ];
        for secret in secrets {
            assert!(!shown.contains(secret), "{secret} em {shown}");
        }
        assert!(shown.contains("conexão recusada"), "{shown}");
    }
}

const COMPOSED: &str = r#"name: Composto
method: GET
url: "{eco}/bot{{do_arquivo}}/{{do_processo}}/{{com_uuid}}"
headers:
- name: X-Api-Key
  value: "{{do_script}}"
before: |
  rq.collectionVariables.set('do_script', '{{prefixo}}-pelo-script');
after: |
  const key = rq.request.headers.get('x-api-key');
  console.log('enviado', rq.request.url, key);
  rq.test('chave ' + key, () => rq.expect(key).to.equal('z'));
  rq.test('url', () => rq.expect(rq.request.url).to.equal('z'));
  rq.collectionVariables.set('prefixo', 'trocado');
"#;

/// O valor que sai é o resolvido, e não o texto com `{{prefixo}}` que está guardado.
#[test]
fn reporter_hides_secret_that_cites_another_variable() {
    let dir = collection(&[
        (
            "sendbench.yaml",
            "format: 1\nname: T\nvariables:\n  prefixo: live\n",
        ),
        ("a.yaml", COMPOSED),
        (
            "environments/dev.local.yaml",
            "variables:\n  do_arquivo: \"{{prefixo}}-pelo-arquivo\"\n  com_uuid: \"{{$uuid}}-fixo-longo\"\n",
        ),
    ]);
    for reporter in ["text", "json"] {
        let output = command(dir.path(), &["--env", "dev", "--reporter", reporter])
            .env("SENDBENCH_VAR_do_processo", "{{prefixo}}-pelo-processo")
            .output()
            .unwrap();
        let shown = stdout(&output) + &stderr(&output);
        assert_eq!(output.status.code(), Some(1), "{shown}");
        for secret in ["live", "pelo-", "fixo-"] {
            assert!(!shown.contains(secret), "{secret} em {shown}");
        }
        assert!(shown.contains("/bot***/***/"), "{shown}");
        assert!(shown.contains("chave ***"), "{shown}");
        assert!(shown.contains("expected '***' to equal 'z'"), "{shown}");
    }
}

/// O relatório esconde a query, e a URL enviada sai normalizada: nenhum dos dois
/// pode deixar o segredo irreconhecível para a máscara.
#[test]
fn reporter_hides_secret_that_is_a_url() {
    let port = echo_server().rsplit_once(':').unwrap().1;
    let webhooks = [
        format!("http://127.0.0.1:{port}/hooks/TOKENsecreto?wait=true"),
        format!("http://LOCALHOST:{port}/hooks/TOKENsecreto"),
        format!("http://LOCALHOST:{port}/hooks/TOKENsecreto?wait=true#trecho"),
        format!("http://ana:senha@LOCALHOST:{port}/hooks/TOKENsecreto?wait=true"),
        format!("LOCALHOST:{port}/hooks/x/../TOKENsecreto com espaço?wait=true"),
        // Sem esquema e sem porta, ninguém responde: a URL aparece com o erro.
        "Nao-Existe.invalid/hooks/TOKENsecreto?wait=true".to_owned(),
        "http://nao-existe.invalid:80/hooks/TOKENsecreto".to_owned(),
    ];
    let own_query = "query:\n- name: pagina\n  value: dois\n";
    let after = "after: |\n  console.log('enviado', rq.request.url);\n";
    for webhook in &webhooks {
        for query in ["", own_query] {
            let request = format!("name: A\nmethod: GET\nurl: \"{{{{webhook}}}}\"\n{query}{after}");
            let local = format!("variables:\n  webhook: \"{webhook}\"\n");
            let dir = collection(&[
                ("a.yaml", &request),
                ("environments/com.local.yaml", &local),
                ("environments/sem.yaml", "variables: {}\n"),
            ]);
            for reporter in ["text", "json"] {
                let args = |env| ["--env", env, "--reporter", reporter];
                let from_file = run(dir.path(), &args("com"));
                let from_process = command(dir.path(), &args("sem"))
                    .env("SENDBENCH_VAR_webhook", webhook)
                    .output()
                    .unwrap();
                for output in [from_file, from_process] {
                    let shown = stdout(&output) + &stderr(&output);
                    assert!(shown.contains("***"), "{webhook}: {shown}");
                    for secret in ["TOKEN", "hooks", "ana", "senha"] {
                        assert!(!shown.contains(secret), "{webhook}: {shown}");
                    }
                }
            }
        }
    }
}

/// O segredo é só um pedaço do endereço e atravessa o `?`.
#[test]
fn reporter_hides_secret_that_goes_from_path_to_query() {
    let request = "name: A\nmethod: GET\nurl: \"{eco}/hooks/{{fim}}&aberto=valor\"\n";
    let dir = collection(&[("a.yaml", request)]);
    for (secret, expected) in [
        ("TOKENsecreto?wait=true", "/hooks/***&aberto=***"),
        ("TOKEN secreto?wait=true", "/hooks/***&aberto=***"),
    ] {
        let output = command(dir.path(), &[])
            .env("SENDBENCH_VAR_fim", secret)
            .output()
            .unwrap();
        let shown = stdout(&output);
        assert!(shown.contains(expected), "{shown}");
    }
}

#[test]
fn credential_made_by_script_is_hidden_even_when_nothing_is_sent() {
    let request = "name: A\nmethod: GET\nurl: \"{{falta}}/x\"\nbefore: |\n  rq.request.headers.set('Authorization', 'Bearer feito-no-script');\n  console.log('feito-no-script', rq.request.headers.get('authorization'));\n";
    let dir = collection(&[("a.yaml", request)]);
    let shown = stdout(&run(dir.path(), &[]));
    assert!(shown.contains("log     *** ***"), "{shown}");
}

#[test]
fn env_var_sets_variable() {
    let request = "name: A\nmethod: GET\nurl: \"{{base}}/por-ambiente\"\n";
    let dir = collection(&[("a.yaml", request)]);
    let output = command(dir.path(), &[])
        .env("SENDBENCH_VAR_base", echo_server())
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(0), "{}", stdout(&output));
    assert_eq!(echo_hits("/por-ambiente"), 1);
}

#[test]
fn external_file_needs_flag() {
    let request = "name: A\nmethod: POST\nurl: \"{eco}/externo\"\nbody:\n  type: multipart\n  parts:\n  - type: file\n    name: f\n    path: ../fora.txt\n";
    let outside = temp_dir();
    fs::write(outside.path().join("fora.txt"), "x").unwrap();
    let root = outside.path().join("colecao");
    fs::create_dir(&root).unwrap();
    fs::write(root.join("sendbench.yaml"), "format: 1\nname: T\n").unwrap();
    fs::write(root.join("a.yaml"), request.replace("{eco}", echo_server())).unwrap();

    let refused = run(&root, &[]);
    assert_eq!(refused.status.code(), Some(1));
    let shown = stdout(&refused);
    assert!(shown.contains("--allow-external-files"), "{shown}");
    let allowed = run(&root, &["--allow-external-files"]);
    assert_eq!(allowed.status.code(), Some(0), "{}", stdout(&allowed));
}

#[test]
fn script_cannot_send_commands_to_the_terminal() {
    let request =
        "name: A\nmethod: GET\nurl: \"{eco}/x\"\nafter: |\n  console.log('a\\u001b[2Jb');\n";
    let dir = collection(&[("a.yaml", request)]);
    let shown = stdout(&run(dir.path(), &[]));
    assert!(shown.contains("[2Jb"), "{shown:?}");
    assert!(!shown.contains('\u{1b}'), "{shown:?}");
}
