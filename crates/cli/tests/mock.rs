//! `sendbench mock` servindo a própria demo do repositório.

use std::io::{BufRead, BufReader, Lines};
use std::process::{Child, ChildStdout, Command, Output, Stdio};

use sendbench_core::test_support::listener;

const DEMO: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../examples/demo");

/// Encerra o mock mesmo quando o teste falha.
struct Mock {
    process: Child,
    lines: Lines<BufReader<ChildStdout>>,
    base: String,
}

impl Drop for Mock {
    fn drop(&mut self) {
        let _ = self.process.kill();
        let _ = self.process.wait();
    }
}

impl Mock {
    /// A porta sai da faixa de teste; se outro teste a pegar antes, tenta outra.
    fn start() -> Self {
        for _ in 0..20 {
            let port = listener().local_addr().unwrap().port();
            let mut process = Command::new(env!("CARGO_BIN_EXE_sendbench"))
                .args(["mock", DEMO, "--port", &port.to_string()])
                .stdout(Stdio::piped())
                .spawn()
                .unwrap();
            let mut lines = BufReader::new(process.stdout.take().unwrap()).lines();
            let base = format!("http://127.0.0.1:{port}");
            let first = lines.next().and_then(Result::ok);
            let mock = Self {
                process,
                lines,
                base,
            };
            if first == Some(format!("mock em {}", mock.base)) {
                return mock;
            }
        }
        panic!("o mock não subiu");
    }
}

fn sendbench(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_sendbench"))
        .args(args)
        .env_remove("SENDBENCH_VAR_base")
        .output()
        .unwrap()
}

#[test]
fn demo_request_is_answered_by_its_own_mock() {
    let mut mock = Mock::start();
    let base = format!("base={}", mock.base);
    let request = format!("{DEMO}/eco/get.yaml");

    let sent = sendbench(&["send", &request, "--env", "local", "--var", &base]);

    let stdout = String::from_utf8(sent.stdout).unwrap();
    assert!(sent.status.success(), "{stdout}");
    assert!(stdout.starts_with("200 OK"), "{stdout}");
    assert!(stdout.contains(r#"{ "origem": "demo" }"#), "{stdout}");
    let hit = mock.lines.by_ref().map(Result::unwrap);
    assert!(hit.take(20).any(|line| line == "GET /eco 200"));

    let ran = sendbench(&["run", DEMO, "--env", "local", "--var", &base]);
    let report = String::from_utf8(ran.stdout).unwrap();
    assert_eq!(ran.status.code(), Some(0), "{report}");
    assert!(report.contains("requests: 11"), "{report}");
}

#[test]
fn port_in_use_is_reported() {
    let taken = listener();
    let port = taken.local_addr().unwrap().port().to_string();

    let output = sendbench(&["mock", DEMO, "--port", &port]);

    assert_eq!(output.status.code(), Some(2));
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(stderr.contains(&format!("porta {port} em uso")), "{stderr}");
}
