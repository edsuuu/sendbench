//! Gravação da coleção em disco: nada some nem é trocado em silêncio.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::process::Command;
use std::time::{Duration, Instant};

use requisita_core::model::{
    Auth, Body, Collection, Environment, Field, Folder, FolderNode, Manifest, Node, NodeContent,
    Request, RequestNode, Variables,
};
use requisita_core::store::{
    Reformat, StoreError, Written, create_collection, create_environment, create_node, delete_node,
    load_collection, move_node, save_environment, set_local_variable, write_collection, write_node,
};
use requisita_core::test_support::temp_dir;

const MANIFEST: &str = "format: 1\nname: Demo\n";
const REQUEST: &str = "name: A\nmethod: GET\nurl: http://a\n";
const COMMENTED: &str = "# importante\nname: A\nmethod: GET\nurl: 'http://a'\n";

/// Coleção com `requisita.yaml` e os arquivos dados.
fn collection(files: &[(&str, &str)]) -> tempfile::TempDir {
    let dir = temp_dir();
    fs::write(dir.path().join("requisita.yaml"), MANIFEST).unwrap();
    for (path, content) in files {
        let path = dir.path().join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, content).unwrap();
    }
    dir
}

/// Tudo que há na pasta, para provar que uma recusa não tocou em nada.
fn snapshot(root: &Path) -> BTreeMap<String, Vec<u8>> {
    let mut files = BTreeMap::new();
    let mut pending = vec![root.to_owned()];
    while let Some(dir) = pending.pop() {
        for entry in fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            let name = path.strip_prefix(root).unwrap().display().to_string();
            if path.is_dir() {
                files.insert(name, Vec::new());
                pending.push(path);
                continue;
            }
            files.insert(name, fs::read(&path).unwrap());
        }
    }
    files
}

fn read(root: &Path, path: &str) -> String {
    fs::read_to_string(root.join(path)).unwrap()
}

fn request(name: &str) -> Request {
    Request {
        name: name.to_owned(),
        method: "GET".to_owned(),
        url: "http://a".to_owned(),
        ..Request::default()
    }
}

fn request_node(name: &str) -> NodeContent {
    NodeContent::Request(request(name))
}

fn folder_node(name: &str) -> NodeContent {
    NodeContent::Folder(Folder {
        name: name.to_owned(),
        ..Folder::default()
    })
}

fn loaded_request(root: &Path, path: &str) -> RequestNode {
    let collection = load_collection(root).unwrap();
    collection.request(path).unwrap().clone()
}

fn variables(pairs: &[(&str, &str)]) -> Variables {
    let pairs = pairs.iter();
    pairs.map(|(k, v)| (k.to_string(), v.to_string())).collect()
}

#[test]
fn header_change_touches_only_its_lines() {
    let dir = collection(&[]);
    let mut content = Request {
        headers: vec![Field::new("Accept", "a/b"), Field::new("X-Id", "1")],
        body: Some(Body::Raw {
            content_type: "application/json".to_owned(),
            text: "{\n  \"nome\": \"Ana\"\n}\n".to_owned(),
        }),
        after: "rq.test('a', () => {});\nconsole.log(1);\n".to_owned(),
        ..request("Criar usuário")
    };
    let path = create_node(dir.path(), "", &NodeContent::Request(content.clone())).unwrap();
    let before = read(dir.path(), &path);

    content.headers[1].value = "2".to_owned();
    let node = NodeContent::Request(content);
    let written = write_node(dir.path(), &path, &node, Reformat::Refuse).unwrap();

    assert_eq!(written, Written::Saved);
    let after = read(dir.path(), &path);
    assert_eq!(before.lines().count(), after.lines().count());
    let changed: Vec<_> = before.lines().zip(after.lines()).collect();
    let changed: Vec<_> = changed.into_iter().filter(|(a, b)| a != b).collect();
    assert_eq!(changed.len(), 1, "{changed:?}");
    assert!(after.contains("  text: |\n"), "{after}");
}

#[test]
fn unchanged_node_is_not_rewritten() {
    let dir = collection(&[("a.yaml", REQUEST)]);
    let file = dir.path().join("a.yaml");
    let old = std::time::SystemTime::UNIX_EPOCH + Duration::from_secs(1_000_000);
    let handle = fs::File::options().write(true).open(&file).unwrap();
    handle.set_modified(old).unwrap();

    let written = write_node(dir.path(), "a.yaml", &request_node("A"), Reformat::Refuse);

    assert_eq!(written.unwrap(), Written::Unchanged);
    assert_eq!(fs::metadata(&file).unwrap().modified().unwrap(), old);
}

#[test]
fn file_with_comments_is_not_silently_rewritten() {
    let dir = collection(&[("a.yaml", COMMENTED)]);
    assert!(loaded_request(dir.path(), "a.yaml").lossy);
    let edited = request_node("B");

    let refused = write_node(dir.path(), "a.yaml", &edited, Reformat::Refuse);
    assert!(matches!(refused, Err(StoreError::WouldLoseFormatting(_))));
    assert_eq!(read(dir.path(), "a.yaml"), COMMENTED);

    let allowed = write_node(dir.path(), "a.yaml", &edited, Reformat::Allow);
    assert_eq!(allowed.unwrap(), Written::Saved);
    let node = loaded_request(dir.path(), "a.yaml");
    assert!(!node.lossy);
    assert_eq!(node.request.name, "B");
}

#[test]
fn confirming_without_editing_converts_the_file() {
    let dir = collection(&[("a.yaml", COMMENTED)]);
    let written = write_node(dir.path(), "a.yaml", &request_node("A"), Reformat::Allow);
    assert_eq!(written.unwrap(), Written::Saved);
    assert_eq!(read(dir.path(), "a.yaml"), REQUEST);
}

#[test]
fn comment_added_after_loading_is_seen_when_writing() {
    let dir = collection(&[("a.yaml", REQUEST)]);
    assert!(!loaded_request(dir.path(), "a.yaml").lossy);
    fs::write(dir.path().join("a.yaml"), COMMENTED).unwrap();
    let refused = write_node(dir.path(), "a.yaml", &request_node("B"), Reformat::Refuse);
    assert!(matches!(refused, Err(StoreError::WouldLoseFormatting(_))));
}

#[test]
fn every_kind_of_file_reports_lossy() {
    let dir = collection(&[
        ("requisita.yaml", "# c\nformat: 1\nname: Demo\n"),
        ("p/folder.yaml", "# c\nname: P\n"),
        ("environments/dev.yaml", "# c\nvariables:\n  a: b\n"),
        ("environments/dev.local.yaml", "variables:\n  a: \"b\"\n"),
    ]);
    let loaded = load_collection(dir.path()).unwrap();
    let Node::Folder(folder) = &loaded.children[0] else {
        panic!("esperava pasta");
    };
    assert!(loaded.lossy);
    assert!(folder.lossy);
    assert!(loaded.environments[0].lossy);
    assert!(loaded.environments[0].local_lossy);
}

#[test]
fn windows_line_endings_are_kept_and_not_lossy() {
    let windows = REQUEST.replace('\n', "\r\n");
    let dir = collection(&[("a.yaml", &windows)]);
    assert!(!loaded_request(dir.path(), "a.yaml").lossy);
    write_node(dir.path(), "a.yaml", &request_node("B"), Reformat::Refuse).unwrap();
    assert_eq!(
        read(dir.path(), "a.yaml"),
        windows.replace("name: A", "name: B")
    );
}

#[test]
fn demo_collection_is_editable() {
    let demo = concat!(env!("CARGO_MANIFEST_DIR"), "/../../examples/demo");
    let loaded = load_collection(Path::new(demo)).unwrap();
    assert!(loaded.problems.is_empty());
    assert!(!loaded.lossy);
    assert!(loaded.environments.iter().all(|e| !e.lossy));
    assert!(!loaded.request("eco/get.yaml").unwrap().lossy);
}

#[test]
fn unknown_field_becomes_problem() {
    let cases = [
        ("raiz.yaml", "extra: 1\n"),
        (
            "bearer.yaml",
            "auth:\n  type: bearer\n  token: a\n  extra: 1\n",
        ),
        ("none.yaml", "auth:\n  type: none\n  extra: 1\n"),
        (
            "body.yaml",
            "body:\n  type: raw\n  content_type: a\n  text: b\n  extra: 1\n",
        ),
    ];
    for (path, tail) in cases {
        let content = format!("{REQUEST}{tail}");
        let dir = collection(&[(path, &content)]);
        let loaded = load_collection(dir.path()).unwrap();
        assert_eq!(loaded.problems.len(), 1, "{path}");
        assert_eq!(loaded.problems[0].path, path);
        assert!(loaded.problems[0].line.is_some(), "{path}");
        assert!(loaded.problems[0].message.contains("extra"), "{path}");

        let written = write_node(dir.path(), path, &request_node("B"), Reformat::Allow);
        assert!(matches!(written, Err(StoreError::Unreadable(_))), "{path}");
        assert_eq!(read(dir.path(), path), content);
    }
}

#[test]
fn newer_format_is_read_only() {
    let dir = collection(&[
        ("requisita.yaml", "format: 2\nname: Futuro\nnovidade: 1\n"),
        ("a.yaml", REQUEST),
        ("p/b.yaml", REQUEST),
        ("environments/dev.yaml", "variables:\n  a: b\n"),
    ]);
    let root = dir.path();
    let before = snapshot(root);
    let loaded = load_collection(root).unwrap();
    assert!(loaded.read_only);
    assert_eq!(loaded.manifest.name, "Futuro");
    assert!(loaded.request("a.yaml").is_some());

    let environment = Environment {
        name: "dev".to_owned(),
        ..Environment::default()
    };
    let manifest = NodeContent::Manifest(Manifest::default());
    let attempts = [
        write_node(root, "a.yaml", &request_node("B"), Reformat::Allow).map(drop),
        write_node(root, "requisita.yaml", &manifest, Reformat::Allow).map(drop),
        create_node(root, "", &request_node("B")).map(drop),
        move_node(root, "a.yaml", "p/a.yaml", 1),
        delete_node(root, "a.yaml"),
        create_environment(root, "novo").map(drop),
        save_environment(root, &environment, Reformat::Allow).map(drop),
        set_local_variable(root, "dev", "a", Some("b")),
    ];
    for (index, attempt) in attempts.into_iter().enumerate() {
        assert!(matches!(attempt, Err(StoreError::NewerFormat)), "{index}");
    }
    assert_eq!(snapshot(root), before);
}

#[test]
fn unreadable_manifest_blocks_writing() {
    let conflict = "<<<<<<< HEAD\nformat: 1\n=======\nformat: 2\n>>>>>>> x\n";
    let dir = collection(&[("requisita.yaml", conflict), ("a.yaml", REQUEST)]);
    let loaded = load_collection(dir.path()).unwrap();
    assert!(loaded.read_only);
    assert_eq!(loaded.problems[0].path, "requisita.yaml");
    assert!(loaded.request("a.yaml").is_some());
    let written = write_node(dir.path(), "a.yaml", &request_node("B"), Reformat::Allow);
    assert!(matches!(written, Err(StoreError::Unreadable(_))));
}

#[test]
fn invalid_yaml_becomes_problem() {
    let dir = collection(&[
        ("boa.yaml", REQUEST),
        ("ruim.yaml", "name: A\nmethod: [\n"),
        ("p/folder.yaml", "name: [\n"),
        ("p/c.yaml", REQUEST),
        ("environments/dev.yaml", "variables: [\n"),
    ]);
    let loaded = load_collection(dir.path()).unwrap();
    assert!(loaded.request("boa.yaml").is_some());
    assert!(loaded.request("p/c.yaml").is_some());
    let mut paths: Vec<_> = loaded.problems.iter().map(|p| p.path.as_str()).collect();
    paths.sort_unstable();
    assert_eq!(
        paths,
        ["environments/dev.yaml", "p/folder.yaml", "ruim.yaml"]
    );
    assert!(loaded.problems.iter().all(|p| p.line.is_some()));
}

#[test]
fn problem_message_does_not_show_file_content() {
    let local = "variables:\n  token: segredo: x\n  outro: segredo\n";
    let dir = collection(&[("environments/dev.local.yaml", local)]);
    let problem = load_collection(dir.path()).unwrap().problems.remove(0);
    assert_eq!(problem.line, Some(2));
    assert!(!problem.message.contains("segredo"), "{}", problem.message);
}

#[test]
fn rejects_path_outside_root() {
    let outside = temp_dir();
    fs::write(outside.path().join("fora.yaml"), REQUEST).unwrap();
    let dir = collection(&[("a.yaml", REQUEST), ("p/b.yaml", REQUEST)]);
    let root = dir.path();
    let absolute = outside.path().join("fora.yaml").display().to_string();
    let mut paths = vec![
        "../fora.yaml",
        "p/../../fora.yaml",
        "p/./b.yaml",
        "p//b.yaml",
        "/fora.yaml",
        "",
        ".oculto.yaml",
        "environments/dev.yaml",
        "p/folder.yaml",
        "requisita.yaml",
        absolute.as_str(),
    ];
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(outside.path(), root.join("pasta-link")).unwrap();
        let target = outside.path().join("fora.yaml");
        std::os::unix::fs::symlink(target, root.join("link.yaml")).unwrap();
        paths.extend(["pasta-link/fora.yaml", "link.yaml"]);
    }
    let before = (snapshot(root), snapshot(outside.path()));
    let is_refused = |result: Result<(), StoreError>, path: &str| {
        assert!(
            matches!(result, Err(StoreError::OutsideRoot(_))),
            "{path}: {result:?}"
        );
    };
    for path in paths {
        let node = request_node("B");
        is_refused(
            write_node(root, path, &node, Reformat::Allow).map(drop),
            path,
        );
        is_refused(delete_node(root, path), path);
        is_refused(move_node(root, path, "novo.yaml", 0), path);
        is_refused(move_node(root, "a.yaml", path, 0), path);
    }
    for parent in ["..", "/", "environments", "p/.."] {
        is_refused(
            create_node(root, parent, &request_node("B")).map(drop),
            parent,
        );
    }
    for name in ["..", "../a", "a/b", "dev.local"] {
        let environment = Environment {
            name: name.to_owned(),
            ..Environment::default()
        };
        is_refused(
            save_environment(root, &environment, Reformat::Allow).map(drop),
            name,
        );
        is_refused(set_local_variable(root, name, "a", Some("b")), name);
    }
    assert_eq!((snapshot(root), snapshot(outside.path())), before);
}

#[test]
fn duplicate_and_reserved_names_get_unique_slug() {
    let dir = collection(&[]);
    let root = dir.path();
    let create = |parent: &str, node: NodeContent| create_node(root, parent, &node).unwrap();
    let cases = [
        ("Criar usuário", "criar-usuario.yaml"),
        ("criar usuario", "criar-usuario-2.yaml"),
        // O mesmo nome com o acento em código separado, como o macOS costuma dar.
        ("Criar usua\u{301}rio", "criar-usuario-3.yaml"),
        ("GET /a/../b", "get-a-b.yaml"),
        ("../../etc/passwd", "etc-passwd.yaml"),
        ("requisita", "requisita-2.yaml"),
        ("Folder", "folder-2.yaml"),
        (" !? ", "sem-nome.yaml"),
        ("日本語", "日本語.yaml"),
    ];
    for (name, path) in cases {
        assert_eq!(create("", request_node(name)), path);
    }
    assert_eq!(create("", folder_node("Environments")), "environments-2");
    assert_eq!(create("", folder_node("Usuários")), "usuarios");
    assert_eq!(
        create("usuarios", folder_node("environments")),
        "usuarios/environments"
    );
    assert_eq!(
        create("usuarios", request_node(&"é".repeat(500))),
        format!("usuarios/{}.yaml", "e".repeat(60))
    );
    let loaded = load_collection(root).unwrap();
    assert!(loaded.problems.is_empty());
    let duplicate = loaded.request("criar-usuario-2.yaml").unwrap();
    assert_eq!(duplicate.request.name, "criar usuario");
}

#[test]
fn create_never_overwrites_existing_file() {
    let dir = collection(&[("a.yaml", "isto não é uma request"), ("p/x.txt", "meu")]);
    let root = dir.path();
    assert_eq!(
        create_node(root, "", &request_node("A")).unwrap(),
        "a-2.yaml"
    );
    assert_eq!(create_node(root, "", &folder_node("P")).unwrap(), "p-2");
    assert_eq!(read(root, "a.yaml"), "isto não é uma request");
    assert!(!root.join("p/folder.yaml").exists());
}

#[test]
fn write_does_not_bring_back_a_deleted_file() {
    let dir = collection(&[]);
    let written = write_node(dir.path(), "a.yaml", &request_node("A"), Reformat::Refuse);
    assert!(matches!(written, Err(StoreError::Missing(_))));
    assert!(!dir.path().join("a.yaml").exists());
}

#[test]
fn folder_without_description_gains_one_when_written() {
    let dir = collection(&[("p/a.yaml", REQUEST)]);
    let written = write_node(
        dir.path(),
        "p",
        &folder_node("Pagamentos"),
        Reformat::Refuse,
    );
    assert_eq!(written.unwrap(), Written::Saved);
    assert_eq!(read(dir.path(), "p/folder.yaml"), "name: Pagamentos\n");
}

#[test]
fn move_changes_place_and_order() {
    let dir = collection(&[("a.yaml", REQUEST), ("p/b.yaml", REQUEST)]);
    let root = dir.path();
    move_node(root, "a.yaml", "p/a.yaml", 7).unwrap();
    assert!(!root.join("a.yaml").exists());
    assert_eq!(loaded_request(root, "p/a.yaml").request.seq, 7);

    move_node(root, "p/a.yaml", "p/a.yaml", 1).unwrap();
    assert_eq!(loaded_request(root, "p/a.yaml").request.seq, 1);

    move_node(root, "p", "q", 3).unwrap();
    assert_eq!(read(root, "q/folder.yaml"), "name: p\nseq: 3\n");
    assert!(root.join("q/b.yaml").exists());
}

#[test]
fn move_never_overwrites_existing_target() {
    let dir = collection(&[
        ("a.yaml", REQUEST),
        ("p/a.yaml", COMMENTED),
        ("q/b.yaml", REQUEST),
    ]);
    let before = snapshot(dir.path());
    let onto_file = move_node(dir.path(), "a.yaml", "p/a.yaml", 1);
    assert!(matches!(onto_file, Err(StoreError::Exists(_))));
    let onto_folder = move_node(dir.path(), "p", "q", 1);
    assert!(matches!(onto_folder, Err(StoreError::Exists(_))));
    let into_itself = move_node(dir.path(), "p", "p/dentro", 1);
    assert!(matches!(into_itself, Err(StoreError::OutsideRoot(_))));
    let nowhere = move_node(dir.path(), "a.yaml", "nada/a.yaml", 1);
    assert!(matches!(nowhere, Err(StoreError::Missing(_))));
    assert_eq!(snapshot(dir.path()), before);
}

#[test]
fn move_of_commented_file_keeps_it_intact() {
    let dir = collection(&[("a.yaml", COMMENTED), ("p/b.yaml", REQUEST)]);
    let reordered = move_node(dir.path(), "a.yaml", "p/a.yaml", 5);
    assert!(matches!(reordered, Err(StoreError::WouldLoseFormatting(_))));
    assert_eq!(read(dir.path(), "a.yaml"), COMMENTED);

    move_node(dir.path(), "a.yaml", "p/a.yaml", 0).unwrap();
    assert_eq!(read(dir.path(), "p/a.yaml"), COMMENTED);
}

#[test]
fn delete_refuses_folder_with_files_the_app_does_not_show() {
    let dir = collection(&[
        ("p/a.yaml", REQUEST),
        ("p/q/b.yaml", REQUEST),
        ("p/q/foto.png", "x"),
    ]);
    let before = snapshot(dir.path());
    let refused = delete_node(dir.path(), "p").unwrap_err();
    assert!(refused.to_string().contains("p/q/foto.png"), "{refused}");
    assert_eq!(snapshot(dir.path()), before);

    // Outra coleção guardada na pasta: o app também não a mostra.
    fs::rename(
        dir.path().join("p/q/foto.png"),
        dir.path().join("p/q/requisita.yaml"),
    )
    .unwrap();
    let refused = delete_node(dir.path(), "p").unwrap_err();
    assert!(
        refused.to_string().contains("p/q/requisita.yaml"),
        "{refused}"
    );
    assert!(dir.path().join("p/a.yaml").exists());

    fs::remove_file(dir.path().join("p/q/requisita.yaml")).unwrap();
    delete_node(dir.path(), "p").unwrap();
    assert!(!dir.path().join("p").exists());
}

#[test]
fn create_refuses_dir_with_requisita_yaml() {
    let dir = collection(&[]);
    let before = snapshot(dir.path());
    let created = create_collection(dir.path(), "Outra");
    assert!(matches!(created, Err(StoreError::AlreadyCollection)));
    assert_eq!(snapshot(dir.path()), before);
}

#[test]
fn create_collection_only_adds_files() {
    let dir = temp_dir();
    fs::write(dir.path().join("README.md"), "meu").unwrap();
    create_collection(dir.path(), "Minha API").unwrap();
    assert_eq!(read(dir.path(), "README.md"), "meu");
    assert_eq!(
        read(dir.path(), "requisita.yaml"),
        "format: 1\nname: Minha API\n"
    );
    assert_eq!(read(dir.path(), ".gitignore"), "*.local.yaml\n");
}

fn imported() -> Collection {
    let node = |name: &str| {
        Node::Request(RequestNode {
            path: String::new(),
            lossy: false,
            request: request(name),
        })
    };
    Collection {
        manifest: Manifest {
            name: "Importada".to_owned(),
            auth: Auth::Bearer {
                token: "{{token}}".to_owned(),
            },
            ..Manifest::default()
        },
        children: vec![
            Node::Folder(FolderNode {
                path: String::new(),
                lossy: false,
                folder: Folder {
                    name: "Usuários".to_owned(),
                    ..Folder::default()
                },
                children: vec![node("Criar"), node("criar")],
            }),
            node("a/b"),
        ],
        environments: vec![
            Environment {
                name: "Produção".to_owned(),
                variables: variables(&[("base", "http://a")]),
                local_variables: variables(&[("token", "abc")]),
                ..Environment::default()
            },
            Environment {
                name: "producao".to_owned(),
                ..Environment::default()
            },
        ],
        ..Collection::default()
    }
}

#[test]
fn import_writes_the_whole_tree() {
    let dir = temp_dir();
    let root = dir.path().join("nova/api");
    write_collection(&root, &imported()).unwrap();
    let files: Vec<_> = snapshot(&root).into_keys().collect();
    assert_eq!(
        files,
        [
            ".gitignore",
            "a-b.yaml",
            "environments",
            "environments/producao-2.yaml",
            "environments/producao.local.yaml",
            "environments/producao.yaml",
            "requisita.yaml",
            "usuarios",
            "usuarios/criar-2.yaml",
            "usuarios/criar.yaml",
            "usuarios/folder.yaml",
        ]
    );
    let loaded = load_collection(&root).unwrap();
    assert!(loaded.problems.is_empty());
    assert_eq!(loaded.manifest, imported().manifest);
    let environment = loaded.environment("producao").unwrap();
    assert_eq!(environment.local_variables["token"], "abc");
}

#[test]
fn import_refuses_non_empty_dir() {
    for (path, content) in [("README.md", "meu"), (".gitignore", "target\n")] {
        let dir = temp_dir();
        fs::write(dir.path().join(path), content).unwrap();
        let before = snapshot(dir.path());
        let written = write_collection(dir.path(), &imported());
        assert!(matches!(written, Err(StoreError::NotEmpty)), "{path}");
        assert_eq!(snapshot(dir.path()), before);
    }
}

#[test]
fn existing_gitignore_is_preserved() {
    let dir = temp_dir();
    let root = dir.path();
    fs::write(root.join(".gitignore"), "# meu\ntarget/").unwrap();
    create_collection(root, "Demo").unwrap();
    let expected = "# meu\ntarget/\n*.local.yaml\n";
    assert_eq!(read(root, ".gitignore"), expected);

    create_environment(root, "dev").unwrap();
    set_local_variable(root, "dev", "token", Some("abc")).unwrap();
    set_local_variable(root, "dev", "token", Some("def")).unwrap();
    assert_eq!(read(root, ".gitignore"), expected);

    fs::write(root.join(".gitignore"), "target/\n").unwrap();
    set_local_variable(root, "dev", "token", Some("ghi")).unwrap();
    assert_eq!(read(root, ".gitignore"), "target/\n*.local.yaml\n");
}

/// O que o Git publicaria com `git add .`.
fn untracked(root: &Path) -> String {
    let git = |args: &[&str]| {
        let output = Command::new("git").args(args).current_dir(root).output();
        let output = output.unwrap();
        assert!(output.status.success(), "{output:?}");
        String::from_utf8(output.stdout).unwrap()
    };
    git(&["init", "--quiet"]);
    git(&["status", "--porcelain", "--untracked-files=all"])
}

#[test]
fn local_file_is_gitignored() {
    let dir = collection(&[("environments/dev.yaml", "variables:\n  a: b\n")]);
    set_local_variable(dir.path(), "dev", "token", Some("abc")).unwrap();
    let status = untracked(dir.path());
    assert!(status.contains("environments/dev.yaml"), "{status}");
    assert!(!status.contains("local.yaml"), "{status}");
    let environments = load_collection(dir.path()).unwrap().environments;
    assert_eq!(environments[0].local_variables["token"], "abc");
}

#[test]
fn hand_made_local_file_is_gitignored_on_load() {
    // Com erro de YAML também: o segredo está lá do mesmo jeito.
    for local in ["variables:\n  token: abc\n", "variables: [abc\n"] {
        let dir = collection(&[
            (".gitignore", "target/"),
            ("environments/dev.local.yaml", local),
        ]);
        load_collection(dir.path()).unwrap();
        load_collection(dir.path()).unwrap();
        let status = untracked(dir.path());
        assert!(!status.contains("local.yaml"), "{status}");
        assert_eq!(read(dir.path(), ".gitignore"), "target/\n*.local.yaml\n");
    }
}

#[test]
fn load_without_local_file_writes_nothing() {
    let dir = collection(&[("environments/dev.yaml", "variables: {}\n")]);
    let before = snapshot(dir.path());
    load_collection(dir.path()).unwrap();
    assert_eq!(snapshot(dir.path()), before);
}

#[cfg(unix)]
#[test]
fn load_reports_gitignore_it_cannot_change() {
    let dir = collection(&[("environments/dev.local.yaml", "variables:\n  a: b\n")]);
    std::os::unix::fs::symlink("nada", dir.path().join(".gitignore")).unwrap();
    let loaded = load_collection(dir.path()).unwrap();
    assert_eq!(loaded.environments[0].local_variables["a"], "b");
    assert_eq!(loaded.problems.len(), 1);
    assert_eq!(loaded.problems[0].path, ".gitignore");
}

#[cfg(unix)]
#[test]
fn symlinked_gitignore_blocks_local_values() {
    let outside = temp_dir();
    let target = outside.path().join("ignore");
    fs::write(&target, "").unwrap();
    let dir = collection(&[("environments/dev.yaml", "variables:\n  a: b\n")]);
    std::os::unix::fs::symlink(&target, dir.path().join(".gitignore")).unwrap();
    let written = set_local_variable(dir.path(), "dev", "token", Some("abc"));
    assert!(matches!(written, Err(StoreError::OutsideRoot(_))));
    assert_eq!(fs::read_to_string(target).unwrap(), "");
    assert!(!dir.path().join("environments/dev.local.yaml").exists());
}

#[test]
fn local_write_on_lossy_file_is_refused() {
    let local = "# senha do João\nvariables:\n  token: abc\n";
    let dir = collection(&[("environments/dev.local.yaml", local)]);
    let written = set_local_variable(dir.path(), "dev", "token", Some("novo"));
    assert!(matches!(written, Err(StoreError::WouldLoseFormatting(_))));
    assert_eq!(read(dir.path(), "environments/dev.local.yaml"), local);
}

#[test]
fn environment_saves_all_or_nothing() {
    let public = "# time\nvariables:\n  base: http://a\n";
    let dir = collection(&[("environments/dev.yaml", public)]);
    let root = dir.path();
    let mut environment = Environment {
        name: "dev".to_owned(),
        variables: variables(&[("base", "http://a")]),
        local_variables: variables(&[("token", "abc")]),
        ..Environment::default()
    };
    // Só a parte local mudou: o arquivo comentado não é tocado nem impede.
    let written = save_environment(root, &environment, Reformat::Refuse).unwrap();
    assert_eq!(written, Written::Saved);
    assert_eq!(read(root, "environments/dev.yaml"), public);

    environment.variables = variables(&[("base", "http://b")]);
    environment.local_variables = variables(&[("token", "novo")]);
    let refused = save_environment(root, &environment, Reformat::Refuse);
    assert!(matches!(refused, Err(StoreError::WouldLoseFormatting(_))));
    let saved = load_collection(root).unwrap().environments.remove(0);
    assert_eq!(saved.local_variables["token"], "abc");

    save_environment(root, &environment, Reformat::Allow).unwrap();
    let saved = load_collection(root).unwrap().environments.remove(0);
    assert_eq!(saved, environment);
}

#[test]
fn new_environment_never_reuses_an_existing_one() {
    let dir = collection(&[
        ("environments/dev.yaml", "variables:\n  a: b\n"),
        ("environments/so.local.yaml", "variables:\n  a: b\n"),
    ]);
    let root = dir.path();
    assert_eq!(create_environment(root, "Dev").unwrap(), "dev-2");
    assert_eq!(create_environment(root, "Só").unwrap(), "so-2");
    assert_eq!(read(root, "environments/dev.yaml"), "variables:\n  a: b\n");

    let unknown = Environment {
        name: "outro".to_owned(),
        ..Environment::default()
    };
    let saved = save_environment(root, &unknown, Reformat::Refuse);
    assert!(matches!(saved, Err(StoreError::Missing(_))));
}

#[cfg(unix)]
#[test]
fn update_keeps_permissions_and_leaves_no_temporary() {
    use std::os::unix::fs::PermissionsExt;
    let dir = collection(&[("a.yaml", REQUEST)]);
    let file = dir.path().join("a.yaml");
    fs::set_permissions(&file, fs::Permissions::from_mode(0o640)).unwrap();
    write_node(dir.path(), "a.yaml", &request_node("B"), Reformat::Refuse).unwrap();
    let mode = fs::metadata(&file).unwrap().permissions().mode();
    assert_eq!(mode & 0o777, 0o640);

    fs::set_permissions(&file, fs::Permissions::from_mode(0o440)).unwrap();
    let written = write_node(dir.path(), "a.yaml", &request_node("C"), Reformat::Refuse);
    assert!(matches!(written, Err(StoreError::Io { .. })));
    let files: Vec<_> = snapshot(dir.path()).into_keys().collect();
    assert_eq!(files, ["a.yaml", "requisita.yaml"]);
    assert!(read(dir.path(), "a.yaml").contains("name: B"));
}

#[test]
fn auth_and_scripts_are_inherited_in_order() {
    let dir = collection(&[
        (
            "requisita.yaml",
            "format: 1\nname: Demo\nauth:\n  type: bearer\n  token: raiz\nbefore: colecao\n",
        ),
        ("p/folder.yaml", "name: P\nbefore: pasta\nafter: pasta\n"),
        ("p/a.yaml", &format!("{REQUEST}before: request\n")),
        ("p/b.yaml", &format!("{REQUEST}auth:\n  type: none\n")),
    ]);
    let loaded = load_collection(dir.path()).unwrap();
    let inherited = loaded.inherited("p/a.yaml").unwrap();
    assert_eq!(inherited.before, ["colecao", "pasta", "request"]);
    assert_eq!(inherited.after, ["pasta"]);
    assert!(matches!(inherited.auth, Auth::Bearer { token } if token == "raiz"));
    assert_eq!(*loaded.inherited("p/b.yaml").unwrap().auth, Auth::None);
    assert!(loaded.inherited("p").is_none());
}

/// A meta vale para o release; em debug só confere que as 500 abrem.
#[test]
fn load_500_requests_under_300ms() {
    let body = "{ \"nome\": \"Ana\", \"itens\": [1, 2, 3] }\n".repeat(20);
    let dir = collection(&[]);
    for folder in 0..10 {
        let parent = create_node(dir.path(), "", &folder_node(&format!("p{folder}"))).unwrap();
        for index in 0..50 {
            let content = Request {
                headers: vec![Field::new("Accept", "application/json")],
                body: Some(Body::Raw {
                    content_type: "application/json".to_owned(),
                    text: body.clone(),
                }),
                after: "rq.test('ok', () => rq.expect(1).to.equal(1));\n".to_owned(),
                ..request(&format!("r{index}"))
            };
            create_node(dir.path(), &parent, &NodeContent::Request(content)).unwrap();
        }
    }
    let load = || {
        let started = Instant::now();
        let loaded = load_collection(dir.path()).unwrap();
        (started.elapsed(), loaded)
    };
    // A melhor de cinco mede o código, não a fila da máquina.
    let (elapsed, loaded) = (0..5)
        .map(|_| load())
        .min_by_key(|(time, _)| *time)
        .unwrap();
    println!("500 requests em {elapsed:?}");
    assert!(loaded.problems.is_empty());
    assert!(loaded.request("p9/r49.yaml").is_some());
    assert!(cfg!(debug_assertions) || elapsed < Duration::from_millis(300));
}
