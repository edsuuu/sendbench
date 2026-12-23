//! Bytes de outra ferramenta viram coleção em memória mais avisos. Nada é gravado
//! aqui; quem grava é [`crate::store::write_collection`].
//!
//! O que não converte vira aviso com o nome do item, e caminho de arquivo nunca
//! entra na coleção.

mod insomnia;
mod postman;
mod scripts;

use std::fs;
use std::io::{self, Read};
use std::path::Path;

use serde::Serialize;
use serde_json::Value;

use crate::model::{Collection, Environment, Node, Request};
use crate::store::slug;

/// Um export maior que isto é recusado antes de ir para a memória.
const MAX_IMPORT_BYTES: u64 = 50 * 1024 * 1024;

#[derive(Debug, thiserror::Error)]
pub enum ImportError {
    #[error("não consegui ler \"{name}\": {source}")]
    Read { name: String, source: io::Error },
    #[error("o arquivo passa de {} MB", MAX_IMPORT_BYTES / 1024 / 1024)]
    TooLarge,
    #[error(
        "não reconheço o arquivo: esperava coleção ou ambiente do Postman v2.1 (JSON) ou coleção do Insomnia v5 (YAML){0}"
    )]
    Unknown(String),
    #[error("a coleção é do Postman {0}; só a v2.1 é importada")]
    Version(&'static str),
    #[error("importe uma coleção por vez")]
    TwoCollections,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Source {
    Postman,
    PostmanEnvironment,
    Insomnia,
}

/// Algo que não veio como era.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Warning {
    /// Nome da request, da pasta (`Pasta / Request`), do ambiente ou da coleção.
    pub item: String,
    pub message: String,
}

#[derive(Debug)]
pub struct Imported {
    /// Os ambientes vão em `collection.environments`, com o nome que o arquivo terá.
    pub collection: Collection,
    pub warnings: Vec<Warning>,
    pub source: Source,
}

/// O que a pessoa lê depois de importar.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Report {
    pub source: Source,
    pub name: String,
    pub folders: usize,
    pub requests: usize,
    /// Os nomes que `--env` aceita.
    pub environments: Vec<String>,
    pub examples: usize,
    /// Trechos de script trazidos, para revisar antes de rodar.
    pub scripts: usize,
    pub warnings: Vec<Warning>,
}

impl Imported {
    pub fn report(&self) -> Report {
        let manifest = &self.collection.manifest;
        let environments = self.collection.environments.iter();
        let mut report = Report {
            source: self.source,
            name: manifest.name.clone(),
            folders: 0,
            requests: 0,
            environments: environments.map(|e| e.name.clone()).collect(),
            examples: 0,
            scripts: count_scripts(&manifest.before, &manifest.after),
            warnings: self.warnings.clone(),
        };
        report.count(&self.collection.children);
        report
    }
}

impl Report {
    fn count(&mut self, nodes: &[Node]) {
        for node in nodes {
            match node {
                Node::Folder(folder) => {
                    self.folders += 1;
                    self.scripts += count_scripts(&folder.folder.before, &folder.folder.after);
                    self.count(&folder.children);
                }
                Node::Request(node) => {
                    let Request {
                        before,
                        after,
                        examples,
                        ..
                    } = &node.request;
                    self.requests += 1;
                    self.examples += examples.len();
                    self.scripts += count_scripts(before, after);
                }
            }
        }
    }
}

fn count_scripts(before: &str, after: &str) -> usize {
    usize::from(!before.is_empty()) + usize::from(!after.is_empty())
}

/// Descobre o formato pelo conteúdo.
///
/// # Errors
/// Arquivo que não é de nenhum dos formatos, inclusive YAML com bomba de alias.
pub fn import_bytes(bytes: &[u8]) -> Result<Imported, ImportError> {
    if bytes.len() as u64 > MAX_IMPORT_BYTES {
        return Err(ImportError::TooLarge);
    }
    let bytes = bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(bytes);
    // JSON primeiro: o parser de YAML não lê todo escape de JSON.
    let document = match serde_json::from_slice(bytes) {
        Ok(document) => document,
        Err(_) => parse_yaml(bytes)?,
    };
    if text_at(&document, "type").contains(".insomnia.") {
        return insomnia::convert(&document);
    }
    postman::convert(&document)
}

fn parse_yaml(bytes: &[u8]) -> Result<Value, ImportError> {
    // Sem isto, `value: no` viraria `false`.
    let options = serde_saphyr::options! { strict_booleans: true };
    serde_saphyr::from_slice_with_options(bytes, options).map_err(|error| {
        // Sem o trecho do arquivo, que pode ter segredo.
        ImportError::Unknown(format!(" ({})", error.without_snippet()))
    })
}

/// Uma coleção e quantos ambientes vierem junto, em qualquer ordem.
///
/// # Errors
/// As de [`import_bytes`], arquivo ilegível ou duas coleções.
pub fn import_files(paths: &[impl AsRef<Path>]) -> Result<Imported, ImportError> {
    let mut collection: Option<Imported> = None;
    let mut environments = Vec::new();
    for path in paths {
        let imported = import_bytes(&read(path.as_ref())?)?;
        if imported.source == Source::PostmanEnvironment {
            environments.push(imported);
        } else if collection.replace(imported).is_some() {
            return Err(ImportError::TwoCollections);
        }
    }
    let mut environments = environments.into_iter();
    let first = collection.or_else(|| environments.next());
    let mut merged = first.ok_or_else(|| ImportError::Unknown(String::new()))?;
    for imported in environments {
        merged.warnings.extend(imported.warnings);
        for environment in imported.collection.environments {
            add_environment(&mut merged.collection.environments, environment);
        }
    }
    Ok(merged)
}

fn read(path: &Path) -> Result<Vec<u8>, ImportError> {
    let failed = |source| ImportError::Read {
        name: path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned(),
        source,
    };
    let mut bytes = Vec::new();
    let file = fs::File::open(path).map_err(failed)?;
    // Um byte a mais, para [`import_bytes`] ver que passou.
    file.take(MAX_IMPORT_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(failed)?;
    Ok(bytes)
}

/// O nome vira o do arquivo, com sufixo se repetir, como [`crate::store`] grava.
fn add_environment(environments: &mut Vec<Environment>, mut environment: Environment) {
    let base = slug(&environment.name);
    let is_taken = |name: &str| environments.iter().any(|known| known.name == name);
    let mut name = base.clone();
    let mut suffix = 2;
    while is_taken(&name) {
        name = format!("{base}-{suffix}");
        suffix += 1;
    }
    environment.name = name;
    environments.push(environment);
}

#[derive(Default)]
struct Notes(Vec<Warning>);

impl Notes {
    fn add(&mut self, item: &str, message: impl Into<String>) {
        let warning = Warning {
            item: item.to_owned(),
            message: message.into(),
        };
        if !self.0.contains(&warning) {
            self.0.push(warning);
        }
    }

    fn scripts(&mut self, item: &str, before: &str, after: &str) {
        for (phase, source) in [("antes", before), ("depois", after)] {
            for warning in scripts::check(source) {
                self.add(item, format!("script \"{phase}\": {warning}"));
            }
        }
    }
}

/// `Pasta / Request`, como o item aparece nos avisos.
fn label(parent: &str, name: &str) -> String {
    match parent {
        "" => name.to_owned(),
        parent => format!("{parent} / {name}"),
    }
}

fn text_at<'a>(value: &'a Value, key: &str) -> &'a str {
    value[key].as_str().unwrap_or_default()
}

fn list_at<'a>(value: &'a Value, key: &str) -> &'a [Value] {
    value[key].as_array().map_or(&[], Vec::as_slice)
}

/// Número e booleano viram texto; o que não existe vira texto vazio.
fn scalar(value: &Value) -> String {
    match value {
        Value::Null => String::new(),
        Value::String(text) => text.clone(),
        other => other.to_string(),
    }
}

/// Troca cada `abre…fecha` pelo que `replace` devolver; `None` mantém como está.
fn replace_between(
    text: &str,
    open: &str,
    close: &str,
    mut replace: impl FnMut(&str) -> Option<String>,
) -> String {
    let mut output = String::new();
    let mut rest = text;
    while let Some((before, after)) = rest.split_once(open) {
        let Some((inside, tail)) = after.split_once(close) else {
            break;
        };
        output.push_str(before);
        match replace(inside.trim()) {
            Some(replacement) => output.push_str(&replacement),
            None => output.push_str(&format!("{open}{inside}{close}")),
        }
        rest = tail;
    }
    output + rest
}

/// `:id` no caminho vira o valor que a outra ferramenta enviava; sem valor, `{{id}}`.
fn fill_path(url: &str, values: &[(String, String)], item: &str, notes: &mut Notes) -> String {
    let end = url.find(['?', '#']).unwrap_or(url.len());
    let (path, query) = url.split_at(end);
    let segments: Vec<_> = path
        .split('/')
        .map(|segment| {
            let name = segment.strip_prefix(':').filter(|name| !name.is_empty());
            let Some(name) = name else {
                return segment.to_owned();
            };
            let value = values.iter().find(|(key, _)| key == name);
            match value {
                Some((_, value)) if !value.is_empty() => value.clone(),
                _ => {
                    notes.add(
                        item,
                        format!("o caminho \":{name}\" não tinha valor; virou {{{{{name}}}}}"),
                    );
                    format!("{{{{{name}}}}}")
                }
            }
        })
        .collect();
    segments.join("/") + query
}
