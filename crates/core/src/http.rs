//! Envia a request já resolvida e devolve a resposta.

use std::error::Error as _;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use reqwest::header::{CONTENT_TYPE, HeaderMap, HeaderName, HeaderValue};
use reqwest::multipart::{Form, Part as FormPart};
use reqwest::redirect::Policy;
use reqwest::{Client, Method, RequestBuilder, Response};
use tempfile::NamedTempFile;

use crate::model::{Body, Field, HttpResponse, Part, ResolvedRequest, Settings};

/// Quanto do corpo fica em memória e vai para a tela.
pub const BODY_LIMIT: usize = 5 * 1024 * 1024;

pub const FORM_CONTENT_TYPE: &str = "application/x-www-form-urlencoded";

/// O que vale para um envio e não está na request.
#[derive(Debug, Clone, Default)]
pub struct SendOptions {
    pub root: PathBuf,
    /// Caminhos canônicos fora da coleção que a pessoa liberou neste envio.
    pub allowed_files: Vec<PathBuf>,
    /// `--allow-external-files` do CLI: libera qualquer arquivo.
    pub allow_any_file: bool,
    /// Onde guardar corpo maior que [`BODY_LIMIT`]. Sem pasta, o excesso é descartado.
    pub spool_dir: Option<PathBuf>,
}

#[derive(Debug, thiserror::Error)]
pub enum HttpError {
    #[error("{0}")]
    Invalid(String),
    #[error("o arquivo {} está fora da coleção", path.display())]
    ExternalFile { path: PathBuf },
    #[error("não consegui ler o arquivo \"{path}\": {source}")]
    File { path: String, source: io::Error },
    #[error("não consegui resolver o nome do servidor (DNS): {0}")]
    Dns(String),
    #[error("conexão recusada: {0}")]
    ConnectionRefused(String),
    #[error("falha de TLS: {0}")]
    Tls(String),
    #[error("tempo esgotado: {0}")]
    Timeout(String),
    #[error("redirecionamentos demais: {0}")]
    TooManyRedirects(String),
    #[error("falha de rede: {0}")]
    Network(String),
}

impl From<reqwest::Error> for HttpError {
    /// Diz o endereço e nunca a URL, que pode ter segredo na query. O texto em inglês da
    /// biblioteca só entra em TLS e em falha de rede, onde é a única pista.
    fn from(error: reqwest::Error) -> Self {
        let address = error.url().map_or_else(String::new, |url| {
            let port = url.port_or_known_default().unwrap_or_default();
            format!("{}:{port}", url.host_str().unwrap_or_default())
        });
        let error = error.without_url();
        let mut cause = error.to_string();
        let mut is_dns = false;
        let mut is_tls = false;
        let mut is_refused = false;
        let mut source = error.source();
        while let Some(current) = source {
            cause = current.to_string();
            is_dns |= cause == "dns error";
            is_tls |= current.is::<rustls::Error>();
            source = current.source();
            // O `source` de um `io::Error` pula o erro que ele embrulha.
            if let Some(io) = current.downcast_ref::<io::Error>() {
                is_refused |= io.kind() == io::ErrorKind::ConnectionRefused;
                if let Some(inner) = io.get_ref() {
                    source = Some(inner);
                }
            }
        }
        if error.is_timeout() {
            Self::Timeout(format!("{address} não respondeu"))
        } else if error.is_redirect() {
            Self::TooManyRedirects(format!("parei em {address}"))
        } else if is_dns {
            Self::Dns(address)
        } else if is_tls {
            Self::Tls(cause)
        } else if is_refused {
            Self::ConnectionRefused(format!("nada atende em {address}"))
        } else {
            Self::Network(cause)
        }
    }
}

/// Os cookies moram no cliente: duram enquanto ele durar.
///
/// # Errors
/// Falha se a configuração de TLS do sistema não carrega.
pub fn build_client(settings: &Settings) -> Result<Client, HttpError> {
    let redirect = match settings.max_redirects {
        0 => Policy::none(),
        limit => Policy::limited(limit as usize),
    };
    let client = Client::builder()
        .user_agent(concat!("sendbench/", env!("CARGO_PKG_VERSION")))
        .redirect(redirect)
        // O `Referer` levaria a query, com o que houver de segredo, a outro servidor.
        .referer(false)
        .cookie_store(true)
        .danger_accept_invalid_certs(!settings.verify_tls)
        .build()?;
    Ok(client)
}

/// # Errors
/// Request inválida, arquivo ilegível ou fora da coleção, ou falha de rede.
pub async fn send(
    request: &ResolvedRequest,
    settings: &Settings,
    options: &SendOptions,
    client: &Client,
) -> Result<HttpResponse, HttpError> {
    let method = Method::from_bytes(request.method.as_bytes())
        .map_err(|_| HttpError::Invalid(format!("método inválido: {}", request.method)))?;
    let mut builder = client.request(method, &request.url);
    // Zero é "sem limite".
    if settings.timeout_ms > 0 {
        builder = builder.timeout(Duration::from_millis(settings.timeout_ms));
    }
    let mut headers = header_map(&request.headers)?;
    builder = with_body(builder, &mut headers, request.body.as_ref(), options).await?;

    let started = Instant::now();
    let response = builder.headers(headers).send().await?;
    let status = response.status();
    let protocol = format!("{:?}", response.version());
    let remote_address = response.remote_addr().map(|address| address.to_string());
    let final_url = response.url().to_string();
    let response_headers = response
        .headers()
        .iter()
        .map(|(name, value)| Field::new(name.as_str(), String::from_utf8_lossy(value.as_bytes())))
        .collect();
    let received = receive(response, settings.max_response_bytes, options).await?;
    Ok(HttpResponse {
        status: status.as_u16(),
        status_text: status.canonical_reason().unwrap_or_default().to_owned(),
        headers: response_headers,
        truncated: received.size_bytes > received.body.len() as u64,
        body: received.body,
        body_file: received.body_file,
        elapsed_ms: started.elapsed().as_millis() as u64,
        size_bytes: received.size_bytes,
        spool_failure: received.spool_failure,
        protocol,
        remote_address,
        final_url,
    })
}

async fn with_body(
    builder: RequestBuilder,
    headers: &mut HeaderMap,
    body: Option<&Body>,
    options: &SendOptions,
) -> Result<RequestBuilder, HttpError> {
    match body {
        None => Ok(builder),
        Some(Body::Raw { content_type, text }) => {
            default_content_type(headers, content_type)?;
            Ok(builder.body(text.clone()))
        }
        Some(Body::Form { fields }) => {
            default_content_type(headers, FORM_CONTENT_TYPE)?;
            Ok(builder.body(form_encoded(fields)))
        }
        Some(Body::Multipart { parts }) => {
            // O limite entre as partes é sorteado aqui: um Content-Type de fora o apagaria.
            headers.remove(CONTENT_TYPE);
            Ok(builder.multipart(multipart(parts, options).await?))
        }
    }
}

fn default_content_type(headers: &mut HeaderMap, content_type: &str) -> Result<(), HttpError> {
    if !headers.contains_key(CONTENT_TYPE) && !content_type.is_empty() {
        headers.insert(CONTENT_TYPE, header_value("content-type", content_type)?);
    }
    Ok(())
}

pub(crate) fn form_encoded(fields: &[Field]) -> String {
    form_urlencoded::Serializer::new(String::new())
        .extend_pairs(
            fields
                .iter()
                .filter(|field| !field.disabled)
                .map(|field| (&field.name, &field.value)),
        )
        .finish()
}

async fn multipart(parts: &[Part], options: &SendOptions) -> Result<Form, HttpError> {
    // Nomes vão como estão, igual ao curl. Os que quebrariam o cabeçalho são recusados.
    let mut form = Form::new().percent_encode_noop();
    for part in parts {
        match part {
            Part::Text {
                name,
                value,
                disabled: false,
            } => form = form.text(part_name(name)?, value.clone()),
            Part::File {
                name,
                path,
                content_type,
                disabled: false,
            } => {
                let name = part_name(name)?;
                let file = file_part(path, content_type.as_deref(), options).await?;
                form = form.part(name, file);
            }
            Part::Text { .. } | Part::File { .. } => {}
        }
    }
    Ok(form)
}

async fn file_part(
    path: &str,
    content_type: Option<&str>,
    options: &SendOptions,
) -> Result<FormPart, HttpError> {
    let canonical = check_file(path, options)?;
    let failed = |source| HttpError::File {
        path: path.to_owned(),
        source,
    };
    let file = tokio::fs::File::open(&canonical).await.map_err(failed)?;
    let length = file.metadata().await.map_err(failed)?.len();
    let file_name = Path::new(path)
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    let mime = file_content_type(path, content_type);
    FormPart::stream_with_length(file, length)
        .file_name(part_name(&file_name)?)
        .mime_str(&mime)
        .map_err(|_| HttpError::Invalid(format!("tipo de conteúdo inválido: {mime}")))
}

/// O tipo escrito na request ou, sem ele, o da extensão.
pub(crate) fn file_content_type(path: &str, content_type: Option<&str>) -> String {
    match content_type {
        Some(content_type) if !content_type.is_empty() => content_type.to_owned(),
        _ => mime_guess::from_path(path)
            .first_or_octet_stream()
            .to_string(),
    }
}

fn part_name(name: &str) -> Result<String, HttpError> {
    if name.contains(|c: char| c == '"' || c.is_control()) {
        return Err(HttpError::Invalid(format!(
            "nome de campo ou de arquivo com aspas ou quebra de linha: {name:?}"
        )));
    }
    Ok(name.to_owned())
}

/// Caminho canônico do arquivo, se ele pode sair neste envio. A conferência vem
/// depois da interpolação e de resolver `..` e link simbólico.
fn check_file(path: &str, options: &SendOptions) -> Result<PathBuf, HttpError> {
    let failed = |source| HttpError::File {
        path: path.to_owned(),
        source,
    };
    let canonical = options.root.join(path).canonicalize().map_err(failed)?;
    let root = options.root.canonicalize().map_err(failed)?;
    let is_allowed = options.allow_any_file
        || canonical.starts_with(&root)
        || options.allowed_files.contains(&canonical);
    if !is_allowed {
        return Err(HttpError::ExternalFile { path: canonical });
    }
    // Um dispositivo como `/dev/zero` não acaba nunca.
    if !canonical.is_file() {
        return Err(failed(io::Error::other("não é um arquivo")));
    }
    Ok(canonical)
}

/// A mesma request com os arquivos conferidos e em caminho absoluto, para quem
/// vai lê-los fora da pasta da coleção, como o comando cURL.
///
/// # Errors
/// Arquivo que não existe ou que está fora da coleção sem permissão.
pub fn with_checked_files(
    request: &ResolvedRequest,
    options: &SendOptions,
) -> Result<ResolvedRequest, HttpError> {
    let mut request = request.clone();
    if let Some(Body::Multipart { parts }) = &mut request.body {
        for part in parts {
            if let Part::File {
                path,
                disabled: false,
                ..
            } = part
            {
                check_file(path, options)?;
                *path = options.root.join(&*path).to_string_lossy().into_owned();
            }
        }
    }
    Ok(request)
}

/// O corpo como chegou: o começo em memória e, se pedido, ele inteiro em arquivo.
struct Received {
    body: Vec<u8>,
    body_file: Option<PathBuf>,
    size_bytes: u64,
    spool_failure: Option<String>,
}

async fn receive(
    mut response: Response,
    ceiling: u64,
    options: &SendOptions,
) -> Result<Received, HttpError> {
    let declared = response.content_length();
    let mut body = Vec::new();
    let mut size_bytes = 0;
    // Largado antes do fim (erro ou cancelamento), o temporário se apaga.
    let mut spool: Option<NamedTempFile> = None;
    let mut spool_failure = None;
    while let Some(chunk) = response.chunk().await? {
        let room = ceiling - size_bytes;
        let is_over = chunk.len() as u64 > room;
        let chunk = &chunk[..chunk.len().min(usize::try_from(room).unwrap_or(usize::MAX))];
        size_bytes += chunk.len() as u64;

        let needs_file = size_bytes > BODY_LIMIT as u64 && spool_failure.is_none();
        if let Some(folder) = options.spool_dir.as_deref().filter(|_| needs_file)
            && let Err(error) = write_spool(&mut spool, folder, &body, chunk)
        {
            spool = None;
            spool_failure = Some(format!("não consegui gravar o corpo inteiro: {error}"));
        }
        body.extend_from_slice(&chunk[..chunk.len().min(BODY_LIMIT - body.len())]);

        if is_over {
            spool = None;
            spool_failure = Some(format!("a resposta passou do teto de {ceiling} bytes"));
            // O resto não é lido: vale o tamanho que o servidor anunciou.
            size_bytes = declared.unwrap_or(0).max(size_bytes + 1);
            break;
        }
    }
    let body_file = match spool.map(NamedTempFile::keep) {
        None => None,
        Some(Ok((_, path))) => Some(path),
        Some(Err(error)) => {
            spool_failure = Some(format!("não consegui guardar o corpo inteiro: {error}"));
            None
        }
    };
    Ok(Received {
        body,
        body_file,
        size_bytes,
        spool_failure: spool_failure.filter(|_| options.spool_dir.is_some()),
    })
}

/// Cria o temporário na primeira vez, já com o que estava só em memória.
fn write_spool(
    spool: &mut Option<NamedTempFile>,
    folder: &Path,
    body: &[u8],
    chunk: &[u8],
) -> io::Result<()> {
    let file = match spool {
        Some(file) => file,
        None => {
            fs::create_dir_all(folder)?;
            let file = spool.insert(NamedTempFile::new_in(folder)?);
            file.write_all(body)?;
            file
        }
    };
    file.write_all(chunk)
}

fn header_map(fields: &[Field]) -> Result<HeaderMap, HttpError> {
    let mut headers = HeaderMap::new();
    for field in fields {
        let name = HeaderName::from_bytes(field.name.as_bytes())
            .map_err(|_| HttpError::Invalid(format!("nome de header inválido: {}", field.name)))?;
        headers.append(name, header_value(&field.name, &field.value)?);
    }
    Ok(headers)
}

fn header_value(name: &str, value: &str) -> Result<HeaderValue, HttpError> {
    HeaderValue::from_bytes(value.as_bytes())
        .map_err(|_| HttpError::Invalid(format!("valor inválido no header {name}")))
}
