//! A request como comando `curl` para shell POSIX (bash, zsh). Colado, o comando
//! não lê arquivo local por conta própria: só os campos de arquivo do multipart.

use std::fmt::Write as _;

use reqwest::Method;
use reqwest::header::HeaderName;

use crate::http::{file_content_type, form_encoded};
use crate::model::{Body, Field, Part, ResolvedRequest};

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum CurlError {
    #[error("nome de header inválido: {0:?}")]
    HeaderName(String),
    #[error("{0} não cabe num comando cURL")]
    Unsupported(&'static str),
}

/// Caminho de arquivo sai como está na request: quem chama passa antes por
/// [`crate::http::with_checked_files`].
///
/// ponytail: os ajustes da coleção (TLS, redirecionamento, tempo limite) e os
/// cookies da sessão não vão para o comando.
///
/// # Errors
/// Nome de header ou método fora da gramática do HTTP, URL que não é HTTP ou
/// texto que um comando de shell não consegue carregar.
pub fn to_curl(request: &ResolvedRequest) -> Result<String, CurlError> {
    let url = &request.url;
    if !url.starts_with("http://") && !url.starts_with("https://") {
        return Err(CurlError::Unsupported("URL que não é http nem https"));
    }
    let mut arguments = vec!["--globoff".to_owned(), format!("--url {}", quote(url)?)];
    let method = &request.method;
    if Method::from_bytes(method.as_bytes()).is_err() {
        return Err(CurlError::Unsupported("método inválido"));
    }
    if method == "HEAD" {
        if request.body.is_some() {
            return Err(CurlError::Unsupported("HEAD com corpo"));
        }
        // Com `--request HEAD` o curl espera um corpo que não vem.
        arguments.push("--head".to_owned());
    } else {
        arguments.push(format!("--request {}", quote(method)?));
    }

    let is_multipart = matches!(request.body, Some(Body::Multipart { .. }));
    for header in &request.headers {
        if is_multipart && header.name.eq_ignore_ascii_case("content-type") {
            continue;
        }
        arguments.push(header_argument(header)?);
    }

    match &request.body {
        None => {}
        Some(Body::Raw { content_type, text }) => {
            let has_type = request
                .headers
                .iter()
                .any(|header| header.name.eq_ignore_ascii_case("content-type"));
            if !has_type {
                // Sem isto o curl diria que o corpo é um formulário.
                arguments.push(if content_type.is_empty() {
                    "--header 'Content-Type:'".to_owned()
                } else {
                    header_argument(&Field::new("Content-Type", content_type))?
                });
            }
            arguments.push(format!("--data-raw {}", quote(text)?));
        }
        Some(Body::Form { fields }) => {
            arguments.push(format!("--data-raw {}", quote(&form_encoded(fields))?));
        }
        Some(Body::Multipart { parts }) => {
            for part in parts {
                arguments.extend(part_argument(part)?);
            }
        }
    }
    Ok(format!("curl {}", arguments.join(" \\\n  ")))
}

fn header_argument(header: &Field) -> Result<String, CurlError> {
    // Um nome começado por `@` faria o curl ler um arquivo.
    if HeaderName::from_bytes(header.name.as_bytes()).is_err() {
        return Err(CurlError::HeaderName(header.name.clone()));
    }
    if header.value.contains(|c: char| c.is_control() && c != '\t') {
        return Err(CurlError::Unsupported("header com quebra de linha"));
    }
    // `Nome:` tira o header; `Nome;` manda vazio.
    let line = if header.value.trim().is_empty() {
        format!("{};", header.name)
    } else {
        format!("{}: {}", header.name, header.value)
    };
    Ok(format!("--header {}", quote(&line)?))
}

fn part_argument(part: &Part) -> Result<Option<String>, CurlError> {
    match part {
        Part::Text {
            name,
            value,
            disabled: false,
        } => {
            let field = format!("{}={value}", part_name(name)?);
            Ok(Some(format!("--form-string {}", quote(&field)?)))
        }
        Part::File {
            name,
            path,
            content_type,
            disabled: false,
        } => {
            let mime = file_content_type(path, content_type.as_deref());
            if !is_plain_mime(&mime) {
                return Err(CurlError::Unsupported(
                    "tipo de arquivo com parâmetro além de charset",
                ));
            }
            let path = path.replace('\\', "\\\\").replace('"', "\\\"");
            let field = format!("{}=@\"{path}\";type={mime}", part_name(name)?);
            Ok(Some(format!("-F {}", quote(&field)?)))
        }
        Part::Text { .. } | Part::File { .. } => Ok(None),
    }
}

/// `tipo/subtipo`, com no máximo um `charset`. O `-F` continua lendo o que vem
/// depois do tipo, e `;headers=@x` ou `,x` abririam o arquivo `x`.
fn is_plain_mime(mime: &str) -> bool {
    let is_token = |text: &str| {
        !text.is_empty()
            && text
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || "+-._".contains(c))
    };
    let (essence, parameter) = match mime.split_once(';') {
        Some((essence, parameter)) => (essence, Some(parameter.trim_start())),
        None => (mime, None),
    };
    let is_essence = essence
        .split_once('/')
        .is_some_and(|(kind, subtype)| is_token(kind) && is_token(subtype));
    let is_charset =
        parameter.is_none_or(|parameter| parameter.strip_prefix("charset=").is_some_and(is_token));
    is_essence && is_charset
}

/// O curl separa nome e valor no primeiro `=`.
fn part_name(name: &str) -> Result<&str, CurlError> {
    if name.is_empty() || name.contains(|c: char| c == '=' || c == '"' || c.is_control()) {
        return Err(CurlError::Unsupported(
            "nome de campo vazio, com `=`, aspas ou quebra de linha",
        ));
    }
    Ok(name)
}

/// Entre aspas simples o shell não interpreta nada; a própria aspa sai e volta.
///
/// Mas o terminal age antes do shell: um Ctrl+C cru cancela a linha, e o resto do texto colado
/// roda como comando. Por isso caractere de controle sai escrito, em `$'\xNN'`.
fn quote(text: &str) -> Result<String, CurlError> {
    if text.contains('\0') {
        return Err(CurlError::Unsupported("byte zero"));
    }
    let mut quoted = String::from("'");
    for character in text.chars() {
        match character {
            '\'' => quoted.push_str(r"'\''"),
            '\n' | '\t' => quoted.push(character),
            _ if character.is_control() => {
                quoted.push_str("'$'");
                for byte in character.encode_utf8(&mut [0; 4]).bytes() {
                    // Escrever numa String não falha.
                    let _ = write!(quoted, "\\x{byte:02x}");
                }
                quoted.push_str("''");
            }
            _ => quoted.push(character),
        }
    }
    quoted.push('\'');
    Ok(quoted)
}
