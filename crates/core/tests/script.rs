//! O sandbox: o que o script pode, o que não pode e o que nunca passa por aprovado.

use std::time::{Duration, Instant};

use sendbench_core::model::{
    Body, Environment, Field, HttpResponse, ResolvedRequest, TestResult, Variables,
};
use sendbench_core::script::{
    SUPPORTED_API, ScriptError, ScriptInput, ScriptLimits, ScriptOutput, ScriptResponse, run_script,
};

const ASYNC: &str = "código assíncrono não é suportado";

fn variables(pairs: &[(&str, &str)]) -> Variables {
    let pairs = pairs.iter().map(|(k, v)| (k.to_string(), v.to_string()));
    pairs.collect()
}

fn response(status: u16, body: &str) -> ScriptResponse {
    ScriptResponse::from(&HttpResponse {
        status,
        status_text: "OK".to_owned(),
        headers: vec![Field::new("content-type", "application/json")],
        body: body.as_bytes().to_vec(),
        truncated: false,
        body_file: None,
        elapsed_ms: 12,
        size_bytes: body.len() as u64,
        spool_failure: None,
        protocol: "HTTP/1.1".to_owned(),
        remote_address: Some("127.0.0.1:4010".to_owned()),
        final_url: "http://127.0.0.1:4010/eco?origem=demo".to_owned(),
    })
}

fn input() -> ScriptInput {
    ScriptInput {
        request_name: "Criar".to_owned(),
        request: ResolvedRequest {
            method: "POST".to_owned(),
            url: "{{base}}/usuarios".to_owned(),
            headers: vec![Field::new("X-Um", "1")],
            body: Some(Body::Raw {
                content_type: "application/json".to_owned(),
                text: r#"{"id":1}"#.to_owned(),
            }),
        },
        response: Some(response(200, r#"{"id":7,"itens":[1,2]}"#)),
        collection: variables(&[("base", "http://colecao"), ("so_colecao", "c")]),
        environment: Environment {
            name: "dev".to_owned(),
            variables: variables(&[("base", "http://dev"), ("so_ambiente", "a")]),
            local_variables: variables(&[("token", "do-arquivo")]),
            ..Environment::default()
        },
        runtime: variables(&[("de_antes", "r")]),
        overrides: variables(&[("forcada", "cli")]),
    }
}

fn run(source: &str) -> ScriptOutput {
    run_script(source, &input(), ScriptLimits::default())
}

/// Roda e exige que o script tenha terminado sem erro.
fn run_ok(source: &str) -> ScriptOutput {
    let output = run(source);
    assert_eq!(output.error, None, "{source}");
    output
}

fn error_of(source: &str) -> String {
    let error = run(source).error;
    error.expect("o script deveria falhar").to_string()
}

fn passed(name: &str) -> TestResult {
    TestResult {
        name: name.to_owned(),
        passed: true,
        message: None,
    }
}

#[test]
fn chai_pass_and_fail_are_reported() {
    let output = run_ok(
        "rq.test('bom', () => rq.expect(rq.response.json().id).to.equal(7));
         rq.test('ruim', () => rq.expect(rq.response.json().itens).to.have.lengthOf(3));
         rq.test('quebrado', () => naoExiste());
         rq.test('depois', () => rq.expect({ a: [1] }).to.deep.equal({ a: [1] }));",
    );

    assert_eq!(output.tests[0], passed("bom"));
    assert!(!output.tests[1].passed);
    let message = output.tests[1].message.as_deref().unwrap();
    assert!(message.contains("length of 3 but got 2"), "{message}");
    let message = output.tests[2].message.as_deref().unwrap();
    assert!(message.contains("naoExiste"), "{message}");
    assert_eq!(output.tests[3], passed("depois"));
}

#[test]
fn failure_message_keeps_the_whole_value() {
    let value = "x".repeat(300);
    let output = run_ok(&format!(
        "rq.test('t', () => rq.expect('{value}').to.equal('y'));"
    ));
    let message = output.tests[0].message.as_deref().unwrap();
    assert!(
        message.contains(&value),
        "cortada, a máscara não a acharia: {message}"
    );
}

#[test]
fn infinite_loop_inside_try_catch_is_interrupted() {
    // O limite inclui carregar o chai, que demora numa máquina ocupada.
    let limits = ScriptLimits {
        time_ms: 1500,
        ..ScriptLimits::default()
    };
    let sources = [
        "rq.test('antes', () => {}); while (true) { try { while (true) {} } catch {} }",
        "rq.test('antes', () => {}); rq.test('laço', () => { while (true) {} });",
        "rq.test('antes', () => {}); /(a+)+$/.test('a'.repeat(60) + 'b');",
    ];
    for source in sources {
        let started = Instant::now();
        let output = run_script(source, &input(), limits);
        assert_eq!(output.error, Some(ScriptError::Timeout(1500)), "{source}");
        assert!(started.elapsed() < Duration::from_secs(10), "{source}");
        assert_eq!(output.tests[0], passed("antes"));
        assert!(output.tests.iter().skip(1).all(|test| !test.passed));
    }
}

#[test]
fn default_limits_are_five_seconds_and_32_mb() {
    let limits = ScriptLimits::default();
    assert_eq!(limits.time_ms, 5000);
    assert_eq!(limits.memory_bytes, 32 * 1024 * 1024);
}

#[test]
fn memory_bomb_stops_at_limit() {
    let sources = [
        "const a = []; while (true) a.push(new Array(1000).fill(1));",
        "let s = 'x'; while (true) s += s;",
        "globalThis.a = []; while (true) a.push({ b: { c: [a.length] } });",
        "const m = new Map(); for (let i = 0; ; i++) m.set({ i }, 'v' + i);",
        "new Uint8Array(1024 * 1024 * 1024);",
    ];
    for source in sources {
        let error = run(source).error.expect(source);
        assert!(
            matches!(error, ScriptError::Memory(_) | ScriptError::Thrown(_)),
            "{source}: {error}"
        );
    }
    for source in [sources[0], "let a = []; while (true) a = [a];"] {
        let error = run(source).error;
        assert_eq!(error, Some(ScriptError::Memory(32 * 1024 * 1024)));
    }
}

#[test]
fn endless_recursion_is_an_error() {
    let error = error_of("function f() { return f() + 1; } f();");
    assert!(error.contains("stack"), "{error}");
}

#[test]
fn error_has_type_and_line() {
    let error = error_of("const a = 1;\n\nnaoExiste();");
    assert!(error.contains("ReferenceError"), "{error}");
    assert!(error.contains("linha 3"), "{error}");
    let error = error_of("const a = 1;\nconst = 2;");
    assert!(error.contains("SyntaxError"), "{error}");
    assert!(error.contains("linha 2"), "{error}");
    assert!(error_of("throw 'texto puro'").contains("texto puro"));
}

#[test]
fn error_inside_our_code_points_to_the_line_of_the_script() {
    let cases = [
        ("insomnia.sendRequest('http://x');", 1),
        ("const a = 1;\n\npm.sendRequest('http://x');", 3),
        ("\nrq.expect(1)\n  .to.equal(2);", 3),
        ("\nrq.variables.set('a', undefined);", 2),
        ("const f = () => rq.cookies;\n\n\nf();", 1),
    ];
    for (source, line) in cases {
        let error = error_of(source);
        assert!(
            error.ends_with(&format!("(linha {line})")),
            "{source}: {error}"
        );
    }
}

#[test]
fn what_ran_before_the_error_is_kept() {
    let output = run("console.log('oi'); rq.test('a', () => {}); throw new Error('fim');");
    assert_eq!(output.logs, ["oi"]);
    assert_eq!(output.tests, [passed("a")]);
    assert!(output.error.is_some());
}

#[test]
fn no_require_fetch_process_or_input_global() {
    let output = run_ok(
        "const forbidden = ['require', 'fetch', 'process', 'std', 'os', 'XMLHttpRequest',
           'setTimeout', 'EventTarget', 'chai', 'loadChai', 'input', '__input', 'body', 'print',
           'scriptArgs', 'finish', 'module', 'Deno', 'Bun'];
         console.log(forbidden.filter((name) => typeof globalThis[name] !== 'undefined'));",
    );
    assert_eq!(output.logs, ["[]"]);
    assert!(error_of("import('fs')").contains(ASYNC));
}

#[test]
fn each_run_starts_clean() {
    run_ok("globalThis.rastro = 1; Array.prototype.rastro = 1;");
    let output = run_ok("console.log(typeof rastro, typeof [].rastro)");
    assert_eq!(output.logs, ["undefined undefined"]);
}

#[test]
fn pm_and_insomnia_are_aliases() {
    let output = run_ok("console.log(pm === rq, insomnia === rq, rq.info.requestName)");
    assert_eq!(output.logs, ["true true Criar"]);
}

#[test]
fn undeclared_variable_works_as_in_postman() {
    let output = run_ok("dados = rq.response.json(); console.log(dados.id)");
    assert_eq!(output.logs, ["7"]);
}

#[test]
fn before_script_changes_header_and_variable() {
    let output = run_ok(
        "rq.request.headers.set('x-um', 'novo');
         rq.request.headers.set('X-Dois', 2);
         rq.request.method = 'PUT';
         rq.request.url += '/7';
         rq.request.body = JSON.stringify({ id: 8 });
         rq.variables.set('id', 8);",
    );
    assert_eq!(output.request.method, "PUT");
    assert_eq!(output.request.url, "{{base}}/usuarios/7");
    let headers = [Field::new("x-um", "novo"), Field::new("X-Dois", "2")];
    assert_eq!(output.request.headers, headers);
    let body = Body::Raw {
        content_type: "application/json".to_owned(),
        text: r#"{"id":8}"#.to_owned(),
    };
    assert_eq!(output.request.body, Some(body));
    assert_eq!(output.runtime["id"], "8");
    assert_eq!(output.runtime["de_antes"], "r");
}

#[test]
fn untouched_request_comes_back_the_same() {
    let mut input = input();
    input.request.headers.push(Field {
        disabled: true,
        ..Field::new("X-Desligado", "1")
    });
    let bodies = [
        None,
        Some(Body::Form {
            fields: vec![Field::new("a", "1")],
        }),
        input.request.body.clone(),
    ];
    for body in bodies {
        input.request.body = body;
        let output = run_script("1", &input, ScriptLimits::default());
        assert_eq!(output.error, None);
        assert_eq!(output.request, input.request);
    }
}

#[test]
fn invalid_body_is_an_error() {
    let error = error_of("rq.request.body = { nome: 'Ana' };");
    assert!(error.contains("request.body"), "{error}");
}

#[test]
fn variables_follow_the_precedence_and_the_last_write() {
    let output = run_ok(
        "const show = (...values) => console.log(...values);
         show(rq.variables.get('base'), rq.collectionVariables.get('base'));
         show(rq.environment.get('token'), rq.environment.get('so_colecao'));
         show(rq.environment.get('forcada'), rq.variables.get('constructor'));
         rq.collectionVariables.set('token', 'a');
         show(rq.variables.get('token'));
         rq.environment.set('token', 'b');
         show(rq.variables.get('token'), rq.environment.get('token'));
         rq.environment.unset('token');
         show(rq.environment.get('token'));
         rq.environment.set('objeto', { a: 1 });
         rq.environment.set('nulo', null);",
    );
    let expected = [
        "http://dev http://colecao",
        "do-arquivo undefined",
        "cli undefined",
        "a",
        "b b",
        "undefined",
    ];
    assert_eq!(output.logs, expected);
    assert_eq!(output.environment["token"], None);
    assert_eq!(output.environment["objeto"].as_deref(), Some(r#"{"a":1}"#));
    assert_eq!(output.environment["nulo"].as_deref(), Some(""));
    assert!(!output.runtime.contains_key("token"));
    // Todo valor que passou por uma variável vira segredo, mesmo o já trocado.
    assert!(
        ["a", "b"]
            .iter()
            .all(|v| output.defined.contains(&v.to_string()))
    );
}

#[test]
fn undefined_variable_value_is_an_error() {
    let error = error_of("rq.environment.set('token', rq.response.json().naoTem)");
    assert!(error.contains("token"), "{error}");
}

#[test]
fn response_to_have_status() {
    let output = run_ok(
        "rq.test('código', () => rq.response.to.have.status(200));
         rq.test('texto', () => rq.response.to.have.status('OK'));
         rq.test('errado', () => rq.response.to.have.status(201));
         rq.test('header', () => rq.response.to.have.header('Content-Type'));
         rq.test('sem header', () => rq.response.to.have.header('X-Nada'));
         rq.test('valor', () => rq.response.to.have.header('Content-Type', 'text/xml'));",
    );
    let results: Vec<_> = output.tests.iter().map(|test| test.passed).collect();
    assert_eq!(results, [true, true, false, true, false, false]);
}

#[test]
fn headers_add_and_upsert() {
    let output = run_ok(
        "const { headers } = rq.request;
         headers.add({ key: 'X-Um', value: '2' });
         headers.upsert({ key: 'X-Dois', value: 'a' });
         headers.upsert({ key: 'x-dois', value: 'b' });
         headers.add({ key: 'X-Tres', value: '3' });
         headers.remove('x-tres');
         console.log(headers.get('x-um'), headers.get('X-Tres'));",
    );
    let headers = [
        Field::new("X-Um", "1"),
        Field::new("X-Um", "2"),
        Field::new("x-dois", "b"),
    ];
    assert_eq!(output.request.headers, headers);
    assert_eq!(output.logs, ["1 undefined"]);
    let error = error_of("rq.request.headers.add({ name: 'X', value: '1' })");
    assert!(error.contains("key"), "{error}");
}

#[test]
fn response_to_be_ok() {
    for (status, is_ok) in [(200, true), (204, true), (302, false), (404, false)] {
        let input = ScriptInput {
            response: Some(response(status, "")),
            ..input()
        };
        let source = "rq.test('ok', () => rq.response.to.be.ok);";
        let output = run_script(source, &input, ScriptLimits::default());
        assert_eq!(output.tests[0].passed, is_ok, "{status}");
    }
}

#[test]
fn unknown_assertion_never_passes() {
    let output = run_ok(
        "rq.test('json', () => { rq.response.to.be.json; });
         rq.test('not', () => { rq.response.to.not.be.ok; });",
    );
    assert!(output.tests.iter().all(|test| !test.passed));
    let error = error_of("pm.sendRequest('http://a', () => {})");
    assert!(error.contains("sendRequest não é suportado"), "{error}");
}

#[test]
fn every_supported_api_member_exists() {
    for member in SUPPORTED_API {
        let output = run(&format!("rq.{member}; console.log(typeof rq.{member})"));
        assert_eq!(output.error, None, "{member}");
        let is_assertion = *member == "response.to.be.ok";
        assert_eq!(output.logs[0] == "undefined", is_assertion, "{member}");
    }
    run_ok("console.log(1); console.warn(2); console.error(3);");
}

#[test]
fn async_test_is_reported_as_failure() {
    let sources = [
        "rq.test('t', async () => { throw new Error('x'); });",
        "rq.test('t', async () => {});",
        "rq.test('t', () => Promise.resolve());",
        "rq.test('t', () => ({ then() {} }));",
        "rq.test('t', function* () { throw new Error('nunca roda'); });",
        "rq.test('t', async function* () {});",
    ];
    for source in sources {
        let test = &run(source).tests[0];
        assert!(!test.passed, "{source}");
        let message = test.message.as_deref().unwrap();
        assert!(message.contains("teste assíncrono"), "{source}: {message}");
    }
}

#[test]
fn test_with_done_parameter_is_reported_as_failure() {
    let output = run_ok("rq.test('t', (done) => { console.log('rodou'); done(); });");
    assert!(!output.tests[0].passed);
    let message = output.tests[0].message.as_deref().unwrap();
    assert!(
        message.contains("teste assíncrono não é suportado"),
        "{message}"
    );
    assert!(output.logs.is_empty());
}

#[test]
fn pending_promise_is_an_error() {
    let sources = [
        "Promise.resolve(1).then(() => rq.test('nunca', () => {}));",
        "new Promise(() => {}).then(() => rq.test('nunca', () => {}));",
        "(async () => { await 1; rq.test('nunca', () => {}); })();",
        "rq.test('t', () => { (async () => { await 1; throw new Error('x'); })(); });",
        "queueMicrotask(() => rq.test('nunca', () => {}));",
    ];
    for source in sources {
        assert!(error_of(source).contains(ASYNC), "{source}");
    }
}

#[test]
fn unhandled_rejection_is_an_error() {
    let source = "rq.test('t', () => { (async () => { throw new Error('x'); })(); });";
    assert!(error_of(source).contains(ASYNC));
    assert!(error_of("Promise.reject(new Error('x'))").contains(ASYNC));
}

#[test]
fn tampering_with_builtins_does_not_break_the_host() {
    let sources = [
        "JSON.stringify = () => 'x'; rq.test('a', () => {});",
        "Array.prototype.toJSON = () => { while (true) {} };",
        "Object.prototype.toJSON = () => 1;",
        "globalThis.rq = null; globalThis.console = null;",
        "Object.defineProperty(Object.prototype, 'name', { get() { throw 1; } });",
    ];
    for source in sources {
        let started = Instant::now();
        run(source);
        assert!(started.elapsed() < Duration::from_secs(3), "{source}");
    }
}

#[test]
fn big_response_fits_in_the_limit() {
    let body = format!("[\"{}\"]", "x".repeat(5 * 1024 * 1024 - 4));
    let input = ScriptInput {
        response: Some(response(200, &body)),
        ..input()
    };
    let source = "console.log(rq.response.json()[0].length, rq.response.text().length)";
    let output = run_script(source, &input, ScriptLimits::default());
    assert_eq!(output.error, None);
    assert_eq!(output.logs, ["5242876 5242880"]);
}
