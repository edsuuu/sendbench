//! Tipos da coleção e do resultado de um envio. Nada aqui toca disco ou rede.

use std::path::PathBuf;

use base64::{Engine, engine::general_purpose::STANDARD};
use indexmap::IndexMap;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// Versão mais nova do formato em disco que este programa sabe gravar.
pub const FORMAT: u32 = 1;

pub type Variables = IndexMap<String, String>;

fn is_default<T: Default + PartialEq>(value: &T) -> bool {
    *value == T::default()
}

/// Coleção em memória: o conteúdo de `sendbench.yaml` mais a árvore de pastas e requests.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Collection {
    /// Pasta da coleção. A tela não recebe caminho absoluto.
    #[serde(skip)]
    pub root: PathBuf,
    pub manifest: Manifest,
    /// Regravar `sendbench.yaml` mudaria mais do que a edição.
    pub lossy: bool,
    /// O formato em disco é mais novo que [`FORMAT`].
    pub read_only: bool,
    pub children: Vec<Node>,
    pub environments: Vec<Environment>,
    pub problems: Vec<Problem>,
}

impl Collection {
    pub fn request(&self, rel_path: &str) -> Option<&RequestNode> {
        fn find<'a>(nodes: &'a [Node], rel_path: &str) -> Option<&'a RequestNode> {
            nodes.iter().find_map(|node| match node {
                Node::Folder(folder) => find(&folder.children, rel_path),
                Node::Request(request) => (request.path == rel_path).then_some(request),
            })
        }
        find(&self.children, rel_path)
    }

    pub fn environment(&self, name: &str) -> Option<&Environment> {
        self.environments
            .iter()
            .find(|environment| environment.name == name)
    }

    /// Auth e scripts que valem para uma request. `None` se ela não está na coleção.
    pub fn inherited(&self, rel_path: &str) -> Option<Inherited<'_>> {
        let manifest = &self.manifest;
        let mut inherited = Inherited {
            auth: &Auth::None,
            before: Vec::new(),
            after: Vec::new(),
        };
        inherited.add(&manifest.auth, &manifest.before, &manifest.after);
        let mut nodes = &self.children;
        loop {
            let node = nodes.iter().find(|node| {
                let rest = rel_path.strip_prefix(node.path());
                rest.is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
            })?;
            match node {
                Node::Folder(FolderNode {
                    folder, children, ..
                }) => {
                    inherited.add(&folder.auth, &folder.before, &folder.after);
                    nodes = children;
                }
                Node::Request(RequestNode { request, .. }) => {
                    inherited.add(&request.auth, &request.before, &request.after);
                    return Some(inherited);
                }
            }
        }
    }
}

/// O que uma request recebe da coleção e das pastas, já somado ao que é dela.
#[derive(Debug, Clone, PartialEq)]
pub struct Inherited<'a> {
    /// Nunca é [`Auth::Inherit`].
    pub auth: &'a Auth,
    /// Na ordem em que rodam: coleção, pastas, request. Sem os vazios.
    pub before: Vec<&'a str>,
    pub after: Vec<&'a str>,
}

impl<'a> Inherited<'a> {
    fn add(&mut self, auth: &'a Auth, before: &'a str, after: &'a str) {
        if *auth != Auth::Inherit {
            self.auth = auth;
        }
        self.before.extend(Some(before).filter(|s| !s.is_empty()));
        self.after.extend(Some(after).filter(|s| !s.is_empty()));
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Node {
    Folder(FolderNode),
    Request(RequestNode),
}

impl Node {
    pub fn path(&self) -> &str {
        match self {
            Self::Folder(folder) => &folder.path,
            Self::Request(request) => &request.path,
        }
    }
}

/// Conteúdo a gravar. Em JSON: `{"request": {...}}`, `{"folder": {...}}` ou `{"manifest": {...}}`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NodeContent {
    Manifest(Manifest),
    Folder(Folder),
    Request(Request),
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct FolderNode {
    /// Relativo à raiz da coleção, sempre com `/`.
    pub path: String,
    pub lossy: bool,
    pub folder: Folder,
    pub children: Vec<Node>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct RequestNode {
    /// Relativo à raiz da coleção, sempre com `/`.
    pub path: String,
    pub lossy: bool,
    pub request: Request,
}

/// Conteúdo de `sendbench.yaml`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Manifest {
    pub format: u32,
    pub name: String,
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub variables: Variables,
    #[serde(default, skip_serializing_if = "is_default")]
    pub auth: Auth,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub before: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub after: String,
    #[serde(default, skip_serializing_if = "is_default")]
    pub settings: Settings,
}

impl Default for Manifest {
    fn default() -> Self {
        Self {
            format: FORMAT,
            name: String::new(),
            variables: Variables::new(),
            auth: Auth::default(),
            before: String::new(),
            after: String::new(),
            settings: Settings::default(),
        }
    }
}

/// Conteúdo de `folder.yaml`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Folder {
    pub name: String,
    #[serde(default, skip_serializing_if = "is_default")]
    pub seq: u32,
    #[serde(default, skip_serializing_if = "is_default")]
    pub auth: Auth,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub before: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub after: String,
}

/// Conteúdo de um arquivo de request.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Request {
    pub name: String,
    #[serde(default, skip_serializing_if = "is_default")]
    pub seq: u32,
    pub method: String,
    pub url: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub query: Vec<Field>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub headers: Vec<Field>,
    #[serde(default, skip_serializing_if = "is_default")]
    pub auth: Auth,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub body: Option<Body>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub before: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub after: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub examples: Vec<Example>,
}

/// Par de nome e valor: query, header ou campo de formulário.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Field {
    pub name: String,
    pub value: String,
    #[serde(default, skip_serializing_if = "is_default")]
    pub disabled: bool,
}

impl Field {
    pub fn new(name: impl Into<String>, value: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            value: value.into(),
            disabled: false,
        }
    }
}

/// O `deny_unknown_fields` do serde não vale para variante sem campos: sem isto,
/// `{type: none, extra: 1}` passaria e `extra` sumiria na gravação.
fn no_fields<'de, D: Deserializer<'de>>(deserializer: D) -> Result<(), D::Error> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct NoFields {}
    NoFields::deserialize(deserializer).map(|_| ())
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum Auth {
    /// Usa a da pasta ou da coleção. Na coleção equivale a não ter.
    #[default]
    #[serde(deserialize_with = "no_fields")]
    Inherit,
    #[serde(deserialize_with = "no_fields")]
    None,
    Basic {
        username: String,
        password: String,
    },
    Bearer {
        token: String,
    },
    ApiKey {
        name: String,
        value: String,
        place: ApiKeyPlace,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ApiKeyPlace {
    Header,
    Query,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum Body {
    Raw { content_type: String, text: String },
    Form { fields: Vec<Field> },
    Multipart { parts: Vec<Part> },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum Part {
    Text {
        name: String,
        value: String,
        #[serde(default, skip_serializing_if = "is_default")]
        disabled: bool,
    },
    File {
        name: String,
        path: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        content_type: Option<String>,
        #[serde(default, skip_serializing_if = "is_default")]
        disabled: bool,
    },
}

/// Resposta salva, servida pelo mock.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Example {
    pub name: String,
    pub status: u16,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub headers: Vec<Field>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub body: String,
}

/// Um ambiente: `<nome>.yaml` mais `<nome>.local.yaml`, que fica fora do Git.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Environment {
    /// Nome do arquivo, sem extensão.
    pub name: String,
    pub variables: Variables,
    pub local_variables: Variables,
    #[serde(default)]
    pub lossy: bool,
    #[serde(default)]
    pub local_lossy: bool,
}

/// Ajustes de envio da coleção.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Settings {
    pub timeout_ms: u64,
    pub max_redirects: u32,
    pub verify_tls: bool,
    pub max_response_bytes: u64,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            timeout_ms: 30_000,
            max_redirects: 10,
            verify_tls: true,
            max_response_bytes: 1024 * 1024 * 1024,
        }
    }
}

/// Arquivo que não abriu. O resto da coleção segue utilizável.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Problem {
    pub path: String,
    pub line: Option<u64>,
    pub message: String,
}

/// Request pronta para sair: variáveis trocadas, query na URL, só o que está ligado.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ResolvedRequest {
    pub method: String,
    pub url: String,
    pub headers: Vec<Field>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub body: Option<Body>,
}

/// O que aconteceu ao executar uma request. É o que a tela mostra.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Execution {
    pub path: String,
    pub name: String,
    pub request: ResolvedRequest,
    pub response: Option<HttpResponse>,
    pub tests: Vec<TestResult>,
    pub logs: Vec<String>,
    pub error: Option<String>,
    /// Arquivo fora da coleção que impediu o envio: a tela pede confirmação e
    /// reenvia com ele em `allowed_files`.
    pub external_file: Option<PathBuf>,
}

impl Execution {
    /// Saiu, voltou e nenhum teste falhou. O status da resposta não conta.
    pub fn passed(&self) -> bool {
        self.error.is_none() && self.tests.iter().all(|test| test.passed)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct HttpResponse {
    pub status: u16,
    pub status_text: String,
    pub headers: Vec<Field>,
    /// No máximo [`crate::http::BODY_LIMIT`]. Em JSON vira `{"text"}` ou `{"base64"}`.
    #[serde(serialize_with = "serialize_body")]
    pub body: Vec<u8>,
    /// `body` tem só o início do que o servidor mandou.
    pub truncated: bool,
    /// Corpo inteiro, quando passou do limite e havia onde guardar.
    pub body_file: Option<PathBuf>,
    pub elapsed_ms: u64,
    /// Tamanho real do corpo, mesmo quando `truncated`.
    pub size_bytes: u64,
    /// Por que o corpo inteiro não foi para `body_file`, quando deveria.
    #[serde(skip)]
    pub spool_failure: Option<String>,
    /// `HTTP/1.1` ou `HTTP/2.0`.
    pub protocol: String,
    /// Quem respondeu, como `127.0.0.1:4010`.
    pub remote_address: Option<String>,
    /// O endereço que respondeu. Muda quando há redirecionamento.
    pub final_url: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TestResult {
    pub name: String,
    pub passed: bool,
    pub message: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "snake_case")]
enum BodyJson<'a> {
    Text(&'a str),
    Base64(String),
}

fn serialize_body<S: Serializer>(body: &[u8], serializer: S) -> Result<S::Ok, S::Error> {
    match text_of(body) {
        Some(text) => BodyJson::Text(text),
        None => BodyJson::Base64(STANDARD.encode(body)),
    }
    .serialize(serializer)
}

/// Texto do corpo, ou `None` se for binário. Aceita o último caractere cortado
/// ao meio, o que acontece quando o limite cai dentro dele.
pub fn text_of(body: &[u8]) -> Option<&str> {
    let valid = match std::str::from_utf8(body) {
        Ok(text) => return Some(text),
        Err(error) if error.error_len().is_none() => &body[..error.valid_up_to()],
        Err(_) => return None,
    };
    std::str::from_utf8(valid).ok()
}
