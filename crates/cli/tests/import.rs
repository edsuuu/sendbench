//! `requisita import`: a coleção importada roda e nada é trocado nem vazado.

use std::fs;
use std::path::Path;
use std::process::{Command, Output};

use requisita_core::test_support::{echo_server, temp_dir};

const COLLECTION: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../core/tests/fixtures/postman-collection.json"
);
const ENVIRONMENT: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../core/tests/fixtures/postman-environment.json"
);

fn requisita(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_requisita"))
        .args(args)
        .env_remove("REQUISITA_VAR_base")
        .output()
        .unwrap()
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

fn import(out: &Path) -> Output {
    let out = out.to_str().unwrap();
    requisita(&["import", COLLECTION, ENVIRONMENT, "--out", out])
}

#[test]
fn imported_postman_collection_runs() {
    let folder = temp_dir();
    let out = folder.path().join("loja");

    let imported = import(&out);

    let report = text(&imported.stdout);
    assert!(imported.status.success(), "{}", text(&imported.stderr));
    for expected in [
        "Loja de exemplo",
        "requests: 6",
        "ambientes: local",
        "scripts: 3",
        "Local: a variável desligada \"antiga\" não foi importada",
    ] {
        assert!(report.contains(expected), "{expected}: {report}");
    }
    assert!(!report.contains("token-de-teste"), "{report}");

    let base = format!("base={}", echo_server());
    let out = out.to_str().unwrap();
    let ran = requisita(&["run", out, "--env", "local", "--var", &base]);
    let stdout = text(&ran.stdout);
    assert_eq!(ran.status.code(), Some(0), "{stdout}{}", text(&ran.stderr));
    assert!(stdout.contains("requests: 6"), "{stdout}");
}

#[test]
fn import_refuses_non_empty_dir() {
    let folder = temp_dir();
    let existing = folder.path().join("leia.txt");
    fs::write(&existing, "não mexa").unwrap();

    let refused = import(folder.path());

    assert_eq!(refused.status.code(), Some(2));
    assert!(text(&refused.stderr).contains("vazia"));
    assert!(refused.stdout.is_empty());
    let names: Vec<_> = fs::read_dir(folder.path())
        .unwrap()
        .map(|entry| entry.unwrap().file_name())
        .collect();
    assert_eq!(names, ["leia.txt"]);
    assert_eq!(fs::read_to_string(existing).unwrap(), "não mexa");
}

#[test]
fn imported_collection_ignores_local_files() {
    let folder = temp_dir();
    let out = folder.path().join("loja");
    assert!(import(&out).status.success());
    let git = |args: &[&str]| {
        let output = Command::new("git").arg("-C").arg(&out).args(args).output();
        let output = output.unwrap();
        assert!(output.status.success(), "{}", text(&output.stderr));
        text(&output.stdout)
    };

    git(&["init", "--quiet"]);
    let status = git(&["status", "--porcelain", "--untracked-files=all"]);

    assert!(out.join("environments/local.local.yaml").is_file());
    assert!(status.contains("environments/local.yaml"), "{status}");
    assert!(!status.contains(".local.yaml"), "{status}");
}

#[test]
fn unreadable_file_is_refused_and_nothing_is_created() {
    let folder = temp_dir();
    let out = folder.path().join("nada");
    let out = out.to_str().unwrap();

    let refused = requisita(&["import", "nao-existe.json", "--out", out]);

    assert_eq!(refused.status.code(), Some(2));
    assert!(text(&refused.stderr).contains("nao-existe.json"));
    assert!(!Path::new(out).exists());
}
