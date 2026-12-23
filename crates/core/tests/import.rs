//! Importar do Postman e do Insomnia: o que vira coleção e o que vira aviso.

use std::sync::mpsc;
use std::time::Duration;

use sendbench_core::import::{ImportError, Imported, Source, import_bytes, import_files};
use sendbench_core::model::{ApiKeyPlace, Auth, Body, Field, Node, Part, Request};
use sendbench_core::store::{load_collection, write_collection};
use sendbench_core::test_support::temp_dir;

const POSTMAN: &[u8] = include_bytes!("fixtures/postman-collection.json");
const ENVIRONMENT: &[u8] = include_bytes!("fixtures/postman-environment.json");
const INSOMNIA: &[u8] = include_bytes!("fixtures/insomnia-v5.yaml");
const NOT_SUPPORTED: &[u8] = include_bytes!("fixtures/not-supported.json");

fn request<'a>(imported: &'a Imported, path: &str) -> &'a Request {
    let mut nodes = &imported.collection.children;
    let mut names = path.split('/').peekable();
    while let Some(name) = names.next() {
        let node = nodes.iter().find(|node| match node {
            Node::Folder(folder) => folder.folder.name == name,
            Node::Request(request) => request.request.name == name,
        });
        match node {
            Some(Node::Folder(folder)) => nodes = &folder.children,
            Some(Node::Request(request)) if names.peek().is_none() => return &request.request,
            _ => panic!("não há {path}"),
        }
    }
    panic!("{path} é uma pasta");
}

fn warnings_of(imported: &Imported, item: &str) -> String {
    let warnings = imported.warnings.iter().filter(|w| w.item == item);
    let messages: Vec<_> = warnings.map(|w| w.message.as_str()).collect();
    messages.join("\n")
}

/// Grava em pasta nova e relê: nada pode virar problema nem abrir só para leitura.
fn assert_opens_clean(imported: &Imported) {
    let folder = temp_dir();
    write_collection(folder.path(), &imported.collection).unwrap();
    let loaded = load_collection(folder.path()).unwrap();
    assert_eq!(loaded.problems, []);
    let json = serde_json::to_string(&loaded).unwrap();
    assert!(!json.contains("lossy\":true"), "{json}");
}

#[test]
fn postman_tree_body_auth_scripts_examples_variables() {
    let imported = import_bytes(POSTMAN).unwrap();

    assert_eq!(imported.source, Source::Postman);
    assert_eq!(imported.warnings, []);
    let manifest = &imported.collection.manifest;
    assert_eq!(manifest.name, "Loja de exemplo");
    assert_eq!(manifest.variables["base"], "http://127.0.0.1:4010");
    assert_eq!(manifest.variables["pagina"], "2");
    let bearer = |token: &str| Auth::Bearer {
        token: token.to_owned(),
    };
    assert_eq!(manifest.auth, bearer("{{token}}"));
    assert!(
        manifest
            .after
            .contains("pm.response.to.have.status(200);\n}")
    );

    let list = request(&imported, "Usuários/Listar");
    assert_eq!(list.seq, 1);
    assert_eq!(list.url, "{{base}}/usuarios");
    assert_eq!(list.auth, Auth::Inherit);
    let off = |name: &str, value: &str| Field {
        disabled: true,
        ..Field::new(name, value)
    };
    assert_eq!(
        list.query,
        [
            Field::new("pagina", "{{pagina}}"),
            Field::new("busca", "ana maria"),
            off("ordem", "nome")
        ]
    );
    assert_eq!(
        list.headers,
        [
            Field::new("Accept", "application/json"),
            off("X-Desligado", "1")
        ]
    );
    let example = &list.examples[0];
    assert_eq!(
        (example.name.as_str(), example.status),
        ("lista cheia", 200)
    );
    assert_eq!(
        example.headers,
        [Field::new("Content-Type", "application/json")]
    );
    assert_eq!(example.body, "[{\"id\":1}]");

    let create = request(&imported, "Usuários/Criar");
    assert_eq!(create.seq, 2);
    assert_eq!(create.before, "pm.variables.set('nome', 'Ana');");
    assert!(create.after.starts_with("pm.test('mandou o nome'"));
    assert_eq!(
        create.body,
        Some(Body::Raw {
            content_type: "application/json".to_owned(),
            text: "{ \"nome\": \"{{nome}}\", \"id\": \"{{$uuid}}\" }".to_owned(),
        })
    );
    assert_eq!(create.examples[0].status, 201);

    let one = request(&imported, "Usuários/Ver um");
    assert_eq!(one.url, "{{base}}/usuarios/7");
    assert_eq!(
        one.auth,
        Auth::Basic {
            username: "ana".to_owned(),
            password: "{{senha}}".to_owned()
        }
    );

    let login = request(&imported, "Entrar");
    assert_eq!(login.auth, Auth::None);
    assert_eq!(
        login.body,
        Some(Body::Form {
            fields: vec![Field::new("usuario", "ana")]
        })
    );

    let profile = request(&imported, "Perfil");
    assert_eq!(
        profile.auth,
        Auth::ApiKey {
            name: "chave".to_owned(),
            value: "{{token}}".to_owned(),
            place: ApiKeyPlace::Query,
        }
    );
    assert_eq!(
        profile.body,
        Some(Body::Multipart {
            parts: vec![Part::Text {
                name: "nome".to_owned(),
                value: "Ana".to_owned(),
                disabled: false
            }]
        })
    );

    let Some(Body::Raw { text, .. }) = &request(&imported, "Buscar").body else {
        panic!("esperava corpo raw");
    };
    assert!(
        text.contains(r#""query": "query { usuarios { id } }""#),
        "{text}"
    );
    assert!(
        text.contains(r#""variables": { "limite": {{pagina}} }"#),
        "{text}"
    );
    assert_opens_clean(&imported);
}

#[test]
fn postman_environment_becomes_environment() {
    let imported = import_bytes(ENVIRONMENT).unwrap();

    assert_eq!(imported.source, Source::PostmanEnvironment);
    let environment = imported.collection.environment("local").unwrap();
    assert_eq!(environment.variables["base"], "http://127.0.0.1:4010");
    assert_eq!(environment.variables.len(), 1);
    assert_eq!(environment.local_variables["token"], "token-de-teste");
    assert_eq!(environment.local_variables["senha"], "senha-de-teste");
    assert!(warnings_of(&imported, "Local").contains("antiga"));
}

#[test]
fn collection_and_environment_files_become_one_collection() {
    let folder = temp_dir();
    let files = [
        ("ambiente.json", ENVIRONMENT),
        ("colecao.json", POSTMAN),
        ("outro.json", ENVIRONMENT),
    ];
    let paths = files.map(|(name, bytes)| {
        let path = folder.path().join(name);
        std::fs::write(&path, bytes).unwrap();
        path
    });

    let imported = import_files(&paths).unwrap();

    assert_eq!(imported.source, Source::Postman);
    assert_eq!(imported.collection.manifest.name, "Loja de exemplo");
    let report = imported.report();
    // Nome repetido ganha sufixo, e o relatório diz o que usar em `--env`.
    assert_eq!(report.environments, ["local", "local-2"]);
    assert_eq!(
        (report.folders, report.requests, report.examples),
        (1, 6, 2)
    );
    // Teste da coleção, mais o "antes" e o "depois" de Criar.
    assert_eq!(report.scripts, 3);

    let two = [paths[1].clone(), paths[1].clone()];
    assert!(matches!(
        import_files(&two),
        Err(ImportError::TwoCollections)
    ));
}

#[test]
fn insomnia_tree_and_underscore_variables() {
    let imported = import_bytes(INSOMNIA).unwrap();

    assert_eq!(imported.source, Source::Insomnia);
    assert_eq!(imported.collection.manifest.name, "Biblioteca de exemplo");
    let manifest = &imported.collection.manifest;
    assert_eq!(manifest.variables["base"], "http://127.0.0.1:4010");
    assert_eq!(manifest.variables["livro"], "1");
    assert_eq!(manifest.variables["servidor.regiao"], "sul");

    // A ordem é a do `sortKey`, não a do arquivo.
    let health = request(&imported, "Saúde");
    assert_eq!((health.seq, health.url.as_str()), (1, "{{base}}/saude"));
    let Node::Folder(books) = &imported.collection.children[1] else {
        panic!("esperava a pasta Livros");
    };
    assert_eq!(books.folder.seq, 2);
    assert_eq!(
        books.folder.auth,
        Auth::Bearer {
            token: "{{token}}".to_owned()
        }
    );

    let create = request(&imported, "Livros/Criar livro");
    assert_eq!(create.seq, 1);
    assert_eq!(
        create.body,
        Some(Body::Raw {
            content_type: "application/json".to_owned(),
            text: r#"{ "titulo": "{{titulo}}", "capa": "{{cor da capa}}" }"#.to_owned(),
        })
    );
    assert_eq!(
        create.auth,
        Auth::ApiKey {
            name: "X-Chave".to_owned(),
            value: "{{chave}}".to_owned(),
            place: ApiKeyPlace::Header,
        }
    );
    assert!(create.before.starts_with("insomnia.environment.set"));
    assert!(create.after.starts_with("insomnia.test"));
    // Header da pasta desce para cada request dela.
    assert_eq!(create.headers, [Field::new("X-Cliente", "sendbench")]);

    let show = request(&imported, "Livros/Ver livro");
    assert_eq!(show.url, "{{base}}/livros/{{livro}}");
    assert_eq!(show.auth, Auth::Inherit);
    let hidden = Field {
        disabled: true,
        ..Field::new("oculto", "no")
    };
    assert_eq!(show.query, [Field::new("campos", "titulo"), hidden]);
    assert_eq!(
        show.headers,
        [
            Field::new("X-Cliente", "sendbench"),
            Field::new("Accept", "application/json")
        ]
    );
    assert_opens_clean(&imported);
}

#[test]
fn insomnia_confidential_keys_go_to_local() {
    let imported = import_bytes(INSOMNIA).unwrap();

    let local = imported.collection.environment("local").unwrap();
    assert_eq!(local.local_variables["token"], "token-de-teste");
    assert_eq!(local.local_variables["chave"], "chave-de-teste");
    assert_eq!(local.local_variables["assinatura"], "assinatura-de-teste");
    assert_eq!(local.variables["cor da capa"], "azul");
    assert!(!local.variables.contains_key("token"));
    assert!(
        !imported
            .collection
            .manifest
            .variables
            .contains_key("assinatura")
    );

    // Na pasta importada, o segredo só existe no arquivo que o Git ignora.
    let folder = temp_dir();
    write_collection(folder.path(), &imported.collection).unwrap();
    for file in ["sendbench.yaml", "environments/local.yaml"] {
        let text = std::fs::read_to_string(folder.path().join(file)).unwrap();
        assert!(!text.contains("-de-teste"), "{file}: {text}");
    }
}

#[test]
fn unsupported_items_become_warnings() {
    let imported = import_bytes(NOT_SUPPORTED).unwrap();

    assert!(warnings_of(&imported, "Sobras").contains("descrição"));
    assert!(warnings_of(&imported, "Sobras").contains("desligada"));
    assert!(warnings_of(&imported, "Conta").contains("oauth2"));
    let photo = warnings_of(&imported, "Conta / Foto");
    assert!(photo.contains("campo de arquivo \"arquivo\""), "{photo}");
    assert!(photo.contains("protocolProfileBehavior"), "{photo}");
    assert!(photo.contains("$randomFirstName"), "{photo}");
    assert!(warnings_of(&imported, "Conta / Binário").contains("corpo de arquivo"));
    assert!(warnings_of(&imported, "Comentada").contains("pacote externo"));
    let json = serde_json::to_string(&(&imported.collection, &imported.warnings)).unwrap();
    assert!(!json.contains("fulano"), "caminho de arquivo: {json}");
    let Some(Body::Multipart { parts }) = &request(&imported, "Conta/Foto").body else {
        panic!("esperava multipart");
    };
    assert_eq!(parts.len(), 1);
    let Node::Folder(account) = &imported.collection.children[0] else {
        panic!("esperava a pasta Conta");
    };
    // Herdar usaria a credencial de cima no lugar da que não foi convertida.
    assert_eq!(account.folder.auth, Auth::None);

    let insomnia = br#"
type: collection.insomnia.rest/5.0
name: Sobras
collection:
  - name: Chamada gRPC
    url: localhost:50051
    reflectionApi: { enabled: false }
  - name: Conversa
    url: ws://localhost/chat
    meta: { id: ws-req_1 }
  - name: Com tag
    method: POST
    url: "{{ _.base }}/x"
    headers:
      - name: X-Id
        value: "{% uuid 'v4' %}"
      - name: X-Filtro
        value: "{{ _.nome | upper }}"
    body:
      mimeType: multipart/form-data
      params:
        - name: anexo
          type: file
          fileName: /home/fulano/anexo.pdf
    authentication: { type: oauth2 }
    settings: { encodeUrl: false }
cookieJar:
  name: Default Jar
  cookies:
    - { key: a, value: b }
"#;
    let imported = import_bytes(insomnia).unwrap();
    assert!(warnings_of(&imported, "Chamada gRPC").contains("HTTP"));
    assert!(warnings_of(&imported, "Conversa").contains("HTTP"));
    let tagged = warnings_of(&imported, "Com tag");
    for expected in ["{% uuid %}", "nome | upper", "anexo", "oauth2", "encodeUrl"] {
        assert!(tagged.contains(expected), "{expected}: {tagged}");
    }
    assert!(warnings_of(&imported, "Sobras").contains("cookies"));
    assert_eq!(imported.collection.children.len(), 1);
    let sent = request(&imported, "Com tag");
    // Sem valor, o envio para e diz o nome; a tag não vai como texto.
    assert_eq!(sent.headers[0].value, "{{insomnia_uuid}}");
    let json = serde_json::to_string(&imported.collection).unwrap();
    assert!(!json.contains("fulano"), "{json}");
}

#[test]
fn unsupported_script_api_becomes_warning() {
    let imported = import_bytes(NOT_SUPPORTED).unwrap();

    let old = warnings_of(&imported, "Api velha");
    for member in [
        "pm.sendRequest",
        "pm.globals.set",
        "pm.iterationData.get",
        "pm.variables.replaceIn",
        "postman.setEnvironmentVariable",
    ] {
        assert!(old.contains(member), "{member}: {old}");
    }
    // O ponto que fecha o comentário não faz da linha seguinte um membro.
    let commented = warnings_of(&imported, "Comentada");
    for member in ["pm.globals.set", "require("] {
        assert!(commented.contains(member), "{member}: {commented}");
    }
    assert_eq!(warnings_of(&imported, "Suportado"), "");
}

#[test]
fn async_script_becomes_warning() {
    let imported = import_bytes(NOT_SUPPORTED).unwrap();

    let warnings = warnings_of(&imported, "Assíncrono");
    for expected in ["done", "async", "await", ".then(", "require(", "setTimeout"] {
        assert!(warnings.contains(expected), "{expected}: {warnings}");
    }
}

#[test]
fn postman_formats_that_change_meaning_are_reported() {
    let script = [
        "pm.request.body.raw;",
        "pm.request.url.toString();",
        "pm.expect(pm.response.status).to.equal('OK');",
        "pm.response.size();",
        "pm\n  .globals\n  .get('a');",
        "pm['cookies'].get('a');",
        "tests['ok'] = responseCode.code === 200;",
        "pm.test.skip('x', () => {});",
        "pm.response.to.be.json;",
        "fetch('http://a').\n  then(pronto);",
    ]
    .join("\n");
    let collection = serde_json::json!({
        "info": {
            "name": "T",
            "schema": "https://schema.getpostman.com/json/collection/v2.1.0/collection.json"
        },
        "item": [{
            "name": "A",
            "event": [{ "listen": "test", "script": { "exec": script } }],
            "request": { "method": "GET", "url": "http://a" }
        }]
    });

    let imported = import_bytes(collection.to_string().as_bytes()).unwrap();

    let warnings = warnings_of(&imported, "A");
    for expected in [
        "pm.request.body.raw",
        "pm.request.url.toString",
        "pm.response.status",
        "pm.response.size",
        "pm.globals.get",
        "pm.cookies.get",
        "tests[",
        "responseCode",
        "pm.test.skip",
        "pm.response.to.be.json",
        ".then(",
    ] {
        assert!(warnings.contains(expected), "{expected}: {warnings}");
    }
}

#[test]
fn names_with_slash_and_duplicates_get_unique_slug() {
    let item = serde_json::json!({ "name": "a/b", "request": { "url": "http://a" } });
    let folder = serde_json::json!({ "name": "environments", "item": [item, item] });
    let collection = serde_json::json!({
        "info": {
            "name": "T",
            "schema": "https://schema.getpostman.com/json/collection/v2.1.0/collection.json"
        },
        "item": [folder, item, item, { "name": "sendbench", "request": "http://b" }]
    });
    let imported = import_bytes(collection.to_string().as_bytes()).unwrap();

    let dir = temp_dir();
    write_collection(dir.path(), &imported.collection).unwrap();

    for file in [
        "environments-2/a-b.yaml",
        "environments-2/a-b-2.yaml",
        "a-b.yaml",
        "a-b-2.yaml",
        "sendbench-2.yaml",
    ] {
        assert!(dir.path().join(file).is_file(), "{file}");
    }
    assert_eq!(load_collection(dir.path()).unwrap().problems, []);
}

#[test]
fn unknown_format_is_a_clear_error() {
    let unknown = [
        &b"nome: qualquer\n"[..],
        b"{\"openapi\": \"3.1.0\"}",
        b"[1, 2]",
        b"",
        &[0xff, 0xfe, 0x00],
    ];
    for bytes in unknown {
        let error = import_bytes(bytes).unwrap_err();
        assert!(error.to_string().contains("Postman v2.1"), "{error}");
    }
    let old = br#"{"info":{"name":"T","schema":"https://schema.getpostman.com/json/collection/v2.0.0/collection.json"},"item":[]}"#;
    let error = import_bytes(old).unwrap_err().to_string();
    assert!(error.contains("v2.0"), "{error}");
}

#[test]
fn alias_bomb_is_rejected() {
    let mut bomb = String::from("type: collection.insomnia.rest/5.0\nname: bomba\n");
    bomb.push_str("a0: &a0 [x, x, x, x, x, x, x, x, x, x]\n");
    for level in 1..10 {
        let previous = format!("*a{}", level - 1);
        let items = vec![previous; 10].join(", ");
        bomb.push_str(&format!("a{level}: &a{level} [{items}]\n"));
    }
    bomb.push_str("collection: *a9\n");

    let error = import_bytes(bomb.as_bytes()).unwrap_err();

    assert!(matches!(error, ImportError::Unknown(_)), "{error}");
}

/// Export de verdade traz fim de linha do Windows, tabulação e texto que parece
/// outra coisa em YAML. O que foi gravado tem que voltar igual e editável.
#[test]
fn awkward_text_survives_the_write() {
    let texts = [
        "a\r\nb\r\n",
        "\ta\n\tb",
        "  recuado\nsegunda",
        "fim com espaço \nlinha  ",
        "uma\n\n\n",
        "\n\ncomeça vazio",
        "null",
        "true",
        "007",
        "- item",
        "chave: valor # não é comentário",
        "a\rb",
        "sino\u{7}e separador\u{2028}aqui",
        "\u{feff}marca",
    ];
    let items: Vec<_> = texts
        .iter()
        .enumerate()
        .map(|(index, text)| {
            serde_json::json!({
                "name": format!("r{index}"),
                "request": {
                    "method": "POST",
                    "url": "http://a",
                    "header": [{ "key": "X", "value": text }],
                    "body": { "mode": "raw", "raw": text }
                },
                "response": [{ "name": text, "code": 200, "body": text }]
            })
        })
        .collect();
    let collection = serde_json::json!({
        "info": {
            "name": "T",
            "schema": "https://schema.getpostman.com/json/collection/v2.1.0/collection.json"
        },
        "item": items
    });
    let imported = import_bytes(collection.to_string().as_bytes()).unwrap();
    let dir = temp_dir();

    write_collection(dir.path(), &imported.collection).unwrap();

    let loaded = load_collection(dir.path()).unwrap();
    assert_eq!(loaded.problems, []);
    for (index, text) in texts.iter().enumerate() {
        let Some(node) = loaded.request(&format!("r{index}.yaml")) else {
            panic!("falta r{index}");
        };
        assert_eq!(&node.request, request(&imported, &format!("r{index}")));
        assert!(!node.lossy, "r{index}: {text:?}");
    }
}

#[test]
fn postman_globals_missing_here_become_warnings() {
    let script = |name: &str, line: &str| {
        serde_json::json!({
            "name": name,
            "request": { "url": "http://a" },
            "event": [{ "listen": "test", "script": { "exec": [line] } }]
        })
    };
    let collection = serde_json::json!({
        "info": {
            "name": "T",
            "schema": "https://schema.getpostman.com/json/collection/v2.1.0/collection.json"
        },
        "item": [
            script("lodash", "const _id = _.get(pm.response.json(), 'id');"),
            script("base64", "pm.environment.set('a', btoa(atob('YQ==') + Buffer.from('a')));"),
            script("declarado", "const _ = { a: 1 }; const atob = (x) => x; atob(_.a);"),
        ]
    });

    let imported = import_bytes(collection.to_string().as_bytes()).unwrap();

    let of = |item: &str| {
        let warnings = imported.warnings.iter();
        let found = warnings.filter(|warning| warning.item == item);
        found
            .map(|warning| warning.message.clone())
            .collect::<Vec<_>>()
    };
    assert_eq!(
        of("lodash"),
        ["script \"depois\": `_` não existe no sendbench"]
    );
    assert_eq!(
        of("base64"),
        [
            "script \"depois\": `btoa` não existe no sendbench",
            "script \"depois\": `atob` não existe no sendbench",
            "script \"depois\": `Buffer` não existe no sendbench",
        ]
    );
    assert_eq!(of("declarado"), Vec::<String>::new());
}

/// Biblioteca minificada colada no script. O limite só separa o tempo que cresce
/// com o tamanho do que cresce com o quadrado dele, que aqui passaria de minutos.
#[test]
fn one_line_script_of_a_megabyte_is_scanned_in_time() {
    let library =
        "a.b(c);".repeat(50_000) + &"_.map(a);".repeat(40_000) + &"pm.expect(a),".repeat(25_000);
    let collection = serde_json::json!({
        "info": {
            "name": "T",
            "schema": "https://schema.getpostman.com/json/collection/v2.1.0/collection.json"
        },
        "item": [{
            "name": "Minificada",
            "request": { "url": "http://a" },
            "event": [{
                "listen": "prerequest",
                "script": { "exec": [library + "pm.globals.get('x');"] }
            }]
        }]
    });
    let (sender, receiver) = mpsc::channel();

    std::thread::spawn(move || {
        let imported = import_bytes(collection.to_string().as_bytes()).unwrap();
        sender.send(imported).ok();
    });

    let imported = receiver
        .recv_timeout(Duration::from_secs(60))
        .expect("a varredura do script não terminou em 60 s");
    let warnings = warnings_of(&imported, "Minificada");
    for expected in ["`_` não existe", "`pm.globals.get` não existe"] {
        assert!(warnings.contains(expected), "{expected}: {warnings}");
    }
}

/// Ambiente marcado como privado no Insomnia não sai da máquina de quem usa.
#[test]
fn insomnia_private_environments_go_to_local() {
    let document = br#"
type: collection.insomnia.rest/5.0
name: T
collection: []
environments:
  name: base
  data:
    publico: a
  subEnvironments:
    - name: Meu
      meta:
        id: env_1
        isPrivate: true
      data:
        token: segredo
"#;

    let imported = import_bytes(document).unwrap();

    let environment = imported.collection.environment("meu").unwrap();
    assert!(environment.variables.is_empty(), "{environment:?}");
    assert_eq!(environment.local_variables["token"], "segredo");
}

#[test]
fn insomnia_private_base_environment_goes_to_local() {
    let document = br#"
type: collection.insomnia.rest/5.0
name: T
collection: []
environments:
  name: base
  meta:
    id: env_0
    isPrivate: true
  data:
    token: segredo
"#;

    let imported = import_bytes(document).unwrap();

    assert!(imported.collection.manifest.variables.is_empty());
    let environment = imported.collection.environment("base").unwrap();
    assert_eq!(environment.local_variables["token"], "segredo");
}
