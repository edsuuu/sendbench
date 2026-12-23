//! Scripts, envio e a coleção inteira, contra o eco e com arquivos de verdade.

use std::fs;
use std::ops::ControlFlow;
use std::path::Path;

use requisita_core::execute::{RunRefused, RunSummary, Session, execute_request, run_collection};
use requisita_core::http::{BODY_LIMIT, build_client};
use requisita_core::model::{Execution, Variables};
use requisita_core::store::load_collection;
use requisita_core::test_support::{echo_hits, echo_server, temp_dir};
use serde_json::Value;
use tempfile::TempDir;

const MANIFEST: &str = "format: 1\nname: T\n";

/// `{eco}` nos arquivos vira o endereço do eco.
fn collection(files: &[(&str, &str)]) -> TempDir {
    let dir = temp_dir();
    if !files.iter().any(|(path, _)| *path == "requisita.yaml") {
        fs::write(dir.path().join("requisita.yaml"), MANIFEST).unwrap();
    }
    for (path, content) in files {
        let path = dir.path().join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, content.replace("{eco}", echo_server())).unwrap();
    }
    dir
}

fn session() -> Session {
    Session::new(build_client(&Default::default()).unwrap())
}

async fn run(
    root: &Path,
    folder: Option<&str>,
    session: &mut Session,
) -> Result<(RunSummary, Vec<Execution>), RunRefused> {
    let collection = load_collection(root).unwrap();
    let mut executions = Vec::new();
    let summary = run_collection(&collection, folder, session, |execution, _| {
        executions.push(execution.clone());
        ControlFlow::Continue(())
    })
    .await?;
    Ok((summary, executions))
}

fn echo(execution: &Execution) -> Value {
    let response = execution.response.as_ref();
    let response = response.unwrap_or_else(|| panic!("sem resposta: {:?}", execution.error));
    serde_json::from_slice(&response.body).unwrap()
}

const LOGIN: &str = r#"name: Login
seq: 1
method: POST
url: "{eco}/login"
body:
  type: raw
  content_type: application/json
  text: '{"token":"abc-123"}'
after: |
  const enviado = JSON.parse(rq.response.json().body);
  rq.environment.set('token', enviado.token);
"#;

const PROFILE: &str = r#"name: Perfil
seq: 2
method: GET
url: "{eco}/perfil"
auth:
  type: bearer
  token: "{{token}}"
after: |
  rq.test('levou o token', () => {
    rq.expect(rq.response.json().headers.authorization).to.equal('Bearer abc-123');
  });
"#;

#[tokio::test]
async fn token_from_login_reaches_next_request() {
    let dir = collection(&[
        ("a.yaml", LOGIN),
        ("b.yaml", PROFILE),
        ("environments/dev.yaml", "variables:\n  token: velho\n"),
    ]);
    for environment in [None, Some("dev".to_owned())] {
        let mut session = session();
        session.environment = environment;

        let (summary, executions) = run(dir.path(), None, &mut session).await.unwrap();

        let error = &executions[1].error;
        assert!(
            executions[1].passed(),
            "{error:?} {:?}",
            executions[1].tests
        );
        let expected = RunSummary {
            requests: 2,
            executed: 2,
            failed: 0,
            tests: 1,
            tests_failed: 0,
        };
        assert_eq!(summary, expected);
    }
    // Sem `persist_environment`, nada foi gravado.
    assert!(!dir.path().join("environments/dev.local.yaml").exists());
}

#[tokio::test]
async fn inherited_scripts_run_collection_folder_request() {
    let manifest = "format: 1\nname: T\nbefore: |\n  console.log('coleção');\n  rq.request.headers.set('x-ordem', 'c');\nafter: |\n  console.log('coleção depois');\n";
    let folder = "name: P\nbefore: |\n  console.log('pasta');\n  rq.request.headers.set('x-ordem', rq.request.headers.get('x-ordem') + 'p');\nafter: |\n  console.log('pasta depois');\n";
    let request = "name: A\nmethod: GET\nurl: \"{eco}/ordem\"\nbefore: |\n  console.log('request');\n  rq.request.headers.set('x-ordem', rq.request.headers.get('x-ordem') + 'r');\nafter: |\n  console.log('request depois', rq.request.url.endsWith('/ordem'));\n";
    let dir = collection(&[
        ("requisita.yaml", manifest),
        ("p/folder.yaml", folder),
        ("p/a.yaml", request),
    ]);
    let collection = load_collection(dir.path()).unwrap();

    let execution = execute_request(&collection, "p/a.yaml", &mut session()).await;

    assert_eq!(echo(&execution)["headers"]["x-ordem"], "cpr");
    let logs = [
        "coleção",
        "pasta",
        "request",
        "coleção depois",
        "pasta depois",
        "request depois true",
    ];
    assert_eq!(execution.logs, logs);
}

#[tokio::test]
async fn script_error_fails_request_and_run_continues() {
    let before =
        "name: Antes\nseq: 1\nmethod: GET\nurl: \"{eco}/nao-sai\"\nbefore: |\n  naoExiste();\n";
    let after = "name: Depois\nseq: 2\nmethod: GET\nurl: \"{eco}/sai\"\nafter: |\n  rq.test('bom', () => {});\n  throw new Error('quebrou');\n";
    let good = "name: Boa\nseq: 3\nmethod: GET\nurl: \"{eco}/boa\"\n";
    let dir = collection(&[("a.yaml", before), ("b.yaml", after), ("c.yaml", good)]);

    let (summary, executions) = run(dir.path(), None, &mut session()).await.unwrap();

    assert_eq!((summary.executed, summary.failed), (3, 2));
    let error = executions[0].error.as_deref().unwrap();
    assert!(
        error.starts_with("script \"antes\": ReferenceError"),
        "{error}"
    );
    assert_eq!(echo_hits("/nao-sai"), 0);
    let error = executions[1].error.as_deref().unwrap();
    assert!(
        error.contains("quebrou") && error.contains("linha 2"),
        "{error}"
    );
    assert!(executions[1].response.is_some());
    assert!(executions[1].tests[0].passed);
    assert!(executions[2].passed());
}

#[tokio::test]
async fn a_native_loop_does_not_hold_the_run() {
    let request = "name: A\nmethod: GET\nurl: \"{eco}/preso\"\nbefore: |\n  new Array(4294967295).join('');\n";
    let dir = collection(&[("a.yaml", request)]);
    let started = std::time::Instant::now();

    let (_, executions) = run(dir.path(), None, &mut session()).await.unwrap();

    assert!(started.elapsed().as_secs() < 15);
    let error = executions[0].error.as_deref().unwrap();
    assert!(error.contains("5000 ms"), "{error}");
}

#[tokio::test]
async fn file_path_set_by_script_is_checked() {
    let by_variable = "name: A\nmethod: POST\nurl: \"{eco}/vazou\"\nbody:\n  type: multipart\n  parts:\n  - type: file\n    name: f\n    path: \"{{arquivo}}\"\nbefore: |\n  rq.variables.set('arquivo', '../segredo.txt');\n";
    let by_body = "name: B\nmethod: POST\nurl: \"{eco}/vazou\"\nbefore: |\n  const parts = [{ type: 'file', name: 'f', path: '../segredo.txt' }];\n  rq.request.body = { type: 'multipart', parts };\n";
    let dir = temp_dir();
    fs::write(dir.path().join("segredo.txt"), "x").unwrap();
    let root = dir.path().join("colecao");
    fs::create_dir(&root).unwrap();
    fs::write(root.join("requisita.yaml"), MANIFEST).unwrap();
    for (name, content) in [("a.yaml", by_variable), ("b.yaml", by_body)] {
        fs::write(root.join(name), content.replace("{eco}", echo_server())).unwrap();
    }

    let (_, executions) = run(&root, None, &mut session()).await.unwrap();

    let secret = dir.path().join("segredo.txt").canonicalize().unwrap();
    for execution in executions {
        assert_eq!(execution.external_file.as_ref(), Some(&secret));
        assert!(execution.error.is_some());
    }
    assert_eq!(echo_hits("/vazou"), 0);
}

const OK_REQUEST: &str = "name: A\nmethod: GET\nurl: \"{eco}/recusada\"\n";
const CONFLICT: &str = "<<<<<<< HEAD\nname: A\n=======\nname: B\n>>>>>>> outra\n";

async fn reasons(dir: &TempDir, folder: Option<&str>, environment: Option<&str>) -> Vec<String> {
    let mut session = session();
    session.environment = environment.map(str::to_owned);
    match run(dir.path(), folder, &mut session).await {
        Ok(_) => Vec::new(),
        Err(refused) => refused.reasons,
    }
}

#[tokio::test]
async fn run_refused_when_file_in_scope_has_problem() {
    let cases = [
        ("p/ruim.yaml", Some("p")),
        ("p/folder.yaml", Some("p/filha")),
        ("requisita.yaml", Some("p")),
        ("environments/dev.local.yaml", Some("p")),
        ("q/ruim.yaml", None),
    ];
    for (broken, folder) in cases {
        let dir = collection(&[
            ("p/a.yaml", OK_REQUEST),
            ("p/filha/a.yaml", OK_REQUEST),
            ("environments/dev.yaml", "variables: {}\n"),
            (broken, CONFLICT),
        ]);
        let reasons = reasons(&dir, folder, Some("dev")).await;
        assert_eq!(reasons.len(), 1, "{broken}: {reasons:?}");
        assert!(reasons[0].starts_with(broken), "{reasons:?}");
    }
    assert_eq!(echo_hits("/recusada"), 0);
}

#[tokio::test]
async fn every_reason_is_listed() {
    let dir = collection(&[
        ("requisita.yaml", "format: 9\nname: T\n"),
        ("a.yaml", OK_REQUEST),
    ]);
    let reasons = reasons(&dir, Some("nada"), Some("prod")).await;
    assert_eq!(reasons.len(), 3, "{reasons:?}");
    assert!(reasons[0].contains("formato 9"));
    assert!(reasons[1].contains("prod"));
    assert!(reasons[2].contains("nada"));
}

#[tokio::test]
async fn problem_outside_folder_scope_does_not_refuse() {
    let dir = collection(&[
        ("p/a.yaml", &OK_REQUEST.replace("recusada", "aceita")),
        ("pq/ruim.yaml", CONFLICT),
        ("ruim.yaml", CONFLICT),
        ("environments/outro.yaml", CONFLICT),
    ]);
    assert_eq!(reasons(&dir, Some("p"), None).await, Vec::<String>::new());
}

const SETS_TOKEN: &str =
    "name: A\nmethod: GET\nurl: \"{eco}/x\"\nafter: |\n  rq.environment.set('token', 'novo');\n";

#[tokio::test]
async fn environment_set_is_written_to_the_local_file() {
    let dir = collection(&[
        ("a.yaml", SETS_TOKEN),
        ("environments/dev.yaml", "variables:\n  base: b\n"),
        (
            "environments/dev.local.yaml",
            "variables:\n  velho: antigo\n",
        ),
    ]);
    let mut session = session();
    session.environment = Some("dev".to_owned());
    session.persist_environment = true;

    let (_, executions) = run(dir.path(), None, &mut session).await.unwrap();

    assert_eq!(executions[0].logs, Vec::<String>::new());
    let collection = load_collection(dir.path()).unwrap();
    let local = &collection.environment("dev").unwrap().local_variables;
    assert_eq!(local["token"], "novo");
    let ignored = fs::read_to_string(dir.path().join(".gitignore")).unwrap();
    assert!(ignored.contains("*.local.yaml"));

    let unset = SETS_TOKEN.replace("set('token', 'novo')", "unset('token')");
    fs::write(
        dir.path().join("a.yaml"),
        unset.replace("{eco}", echo_server()),
    )
    .unwrap();
    run(dir.path(), None, &mut session).await.unwrap();
    let collection = load_collection(dir.path()).unwrap();
    let local = &collection.environment("dev").unwrap().local_variables;
    assert!(!local.contains_key("token"));
    assert_eq!(local["velho"], "antigo");
}

#[tokio::test]
async fn environment_set_on_lossy_local_file_is_logged_not_written() {
    let lossy = "# meu token\nvariables:\n  token: velho\n";
    let dir = collection(&[
        ("a.yaml", SETS_TOKEN),
        (
            "b.yaml",
            "name: B\nseq: 2\nmethod: GET\nurl: \"{eco}/{{token}}\"\n",
        ),
        ("environments/dev.yaml", "variables: {}\n"),
        ("environments/dev.local.yaml", lossy),
    ]);
    let mut session = session();
    session.environment = Some("dev".to_owned());
    session.persist_environment = true;

    let (_, executions) = run(dir.path(), None, &mut session).await.unwrap();

    let file = dir.path().join("environments/dev.local.yaml");
    assert_eq!(fs::read_to_string(file).unwrap(), lossy);
    let logs = &executions[0].logs;
    assert!(
        logs[0].contains("token") && logs[0].contains("comentários"),
        "{logs:?}"
    );
    assert_eq!(echo(&executions[1])["path"], "/novo");
}

#[tokio::test]
async fn script_value_stays_in_its_environment() {
    let dir = collection(&[
        ("a.yaml", SETS_TOKEN),
        ("b.yaml", "name: B\nmethod: GET\nurl: \"{eco}/{{token}}\"\n"),
        ("environments/dev.yaml", "variables:\n  token: dev\n"),
        ("environments/prod.yaml", "variables:\n  token: prod\n"),
    ]);
    let collection = load_collection(dir.path()).unwrap();
    let mut session = session();
    session.environment = Some("dev".to_owned());
    execute_request(&collection, "a.yaml", &mut session).await;

    session.environment = Some("prod".to_owned());
    let execution = execute_request(&collection, "b.yaml", &mut session).await;
    assert_eq!(echo(&execution)["path"], "/prod");

    session.environment = Some("dev".to_owned());
    let execution = execute_request(&collection, "b.yaml", &mut session).await;
    assert_eq!(echo(&execution)["path"], "/novo");
}

#[tokio::test]
async fn secrets_keep_values_replaced_later() {
    let twice = SETS_TOKEN.replace("'novo');", "'novo'); rq.environment.set('token', 'outro');");
    let dir = collection(&[
        ("a.yaml", &twice),
        ("environments/dev.yaml", "variables:\n  aberta: publica\n"),
        (
            "environments/dev.local.yaml",
            "variables:\n  senha: local\n",
        ),
    ]);
    let collection = load_collection(dir.path()).unwrap();
    let mut session = session();
    session.overrides = Variables::from([("k".into(), "cli".into())]);
    execute_request(&collection, "a.yaml", &mut session).await;

    let secrets: Vec<_> = session.secrets(&collection).collect();
    for secret in ["local", "cli", "novo", "outro"] {
        assert!(secrets.contains(&secret), "{secret}: {secrets:?}");
    }
    assert!(!secrets.contains(&"publica"));
}

#[tokio::test]
async fn on_result_can_stop_the_run() {
    let request = OK_REQUEST.replace("recusada", "para");
    let dir = collection(&[("a.yaml", &request), ("b.yaml", &request)]);
    let collection = load_collection(dir.path()).unwrap();
    let stop = |_: &Execution, _: &Session| ControlFlow::Break(());
    let summary = run_collection(&collection, None, &mut session(), stop).await;
    let summary = summary.unwrap();
    assert_eq!((summary.requests, summary.executed), (2, 1));
}

#[tokio::test]
async fn script_never_checks_half_a_body() {
    let size = BODY_LIMIT + 1;
    let request = format!(
        "name: A\nmethod: GET\nurl: \"{{eco}}/bytes?size={size}\"\nafter: |\n  rq.test('status', () => rq.response.to.have.status(200));\n  rq.test('tamanho', () => rq.expect(rq.response.size).to.equal({size}));\n  rq.test('texto', () => rq.expect(rq.response.text()).to.not.include('erro'));\n"
    );
    let dir = collection(&[("a.yaml", &request)]);
    let (_, executions) = run(dir.path(), None, &mut session()).await.unwrap();
    let passed: Vec<_> = executions[0].tests.iter().map(|test| test.passed).collect();
    assert_eq!(passed, [true, true, false]);
}

/// Arquivo `lossy` abriria só para leitura na primeira vez que a pessoa usa o app.
#[test]
fn demo_opens_ready_to_edit() {
    let demo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/demo");
    let collection = load_collection(&demo).unwrap();
    assert_eq!(collection.problems, []);
    assert!(collection.request("fluxo/login.yaml").is_some());
    let json = serde_json::to_string(&collection).unwrap();
    assert!(!json.contains("lossy\":true"), "{json}");
}
