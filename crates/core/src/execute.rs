//! Executa requests da coleção: scripts "antes", envio e scripts "depois".

use std::collections::BTreeSet;
use std::ops::ControlFlow;
use std::path::PathBuf;
use std::thread;
use std::time::Duration;

use base64::{Engine, engine::general_purpose::STANDARD};
use indexmap::IndexMap;
use reqwest::{Client, Url};
use serde::Serialize;
use tokio::sync::oneshot;

use crate::http::{self, HttpError, SendOptions};
use crate::model::{
    ApiKeyPlace, Auth, Body, Collection, Environment, Execution, FORMAT, Field, Node, Part,
    Problem, Request, RequestNode, ResolvedRequest, Variables,
};
use crate::script::{
    ScriptError, ScriptInput, ScriptLimits, ScriptOutput, ScriptResponse, run_script,
};
use crate::store::{
    ENVIRONMENTS_DIR, FOLDER_FILE, GITIGNORE_FILE, MANIFEST_FILE, local_file, public_file,
    set_local_variable,
};
use crate::variables::{MissingVariables, Scope, interpolate, interpolate_fixed};

/// Folga para o motor perceber que o tempo acabou e devolver o que já tinha.
const SCRIPT_GRACE: Duration = Duration::from_secs(2);

/// O que dura entre envios da mesma coleção.
#[derive(Debug, Clone)]
pub struct Session {
    pub environment: Option<String>,
    /// `SENDBENCH_VAR_<nome>` e `--var`: ganham de todas as outras.
    pub overrides: Variables,
    /// Definidas por script durante a execução.
    pub runtime: Variables,
    pub client: Client,
    /// `environment.set` grava em `*.local.yaml`.
    pub persist_environment: bool,
    pub spool_dir: Option<PathBuf>,
    pub allowed_files: Vec<PathBuf>,
    pub allow_any_file: bool,
    /// O que `environment.set` e `unset` mudaram, por ambiente e nome.
    environment_changes: IndexMap<(Option<String>, String), EnvironmentChange>,
    /// Todo valor que um script já pôs em variável, mesmo o que foi trocado, e os
    /// segredos que citam outra variável, como saíram em cada envio.
    seen_secrets: BTreeSet<String>,
}

#[derive(Debug, Clone)]
struct EnvironmentChange {
    /// `None` para a variável apagada.
    value: Option<String>,
    is_saved: bool,
}

impl Session {
    pub fn new(client: Client) -> Self {
        Self {
            environment: None,
            overrides: Variables::new(),
            runtime: Variables::new(),
            client,
            persist_environment: false,
            spool_dir: None,
            allowed_files: Vec::new(),
            allow_any_file: false,
            environment_changes: IndexMap::new(),
            seen_secrets: BTreeSet::new(),
        }
    }

    /// Valores que não podem aparecer em relatório: os de `*.local.yaml`, os que
    /// vieram de fora, os que os scripts definiram e, para o que cita outra variável,
    /// também o valor resolvido.
    pub fn secrets<'a>(&'a self, collection: &'a Collection) -> impl Iterator<Item = &'a str> {
        let environments = collection.environments.iter();
        environments
            .flat_map(|environment| environment.local_variables.values())
            .chain(self.overrides.values())
            .chain(&self.seen_secrets)
            .map(String::as_str)
    }

    /// Guarda como cada segredo que cita outra variável sai neste envio. Tem que ser
    /// na hora do envio: depois, um script pode trocar a variável citada.
    fn remember_resolved_secrets(&mut self, collection: &Collection, scope: &Scope) {
        let composed = self
            .secrets(collection)
            .filter(|secret| secret.contains("{{"));
        // Sem valor para o que ele cita, a request que o usa também não sai.
        let resolved: Vec<_> = composed
            .filter_map(|secret| interpolate_fixed(secret, scope).ok())
            .flatten()
            .collect();
        self.seen_secrets.extend(resolved);
    }

    /// Quem releu a coleção do disco chama isto: o que um script gravou já está
    /// nela, e a pessoa pode ter mudado o valor depois.
    pub fn forget_saved_environment(&mut self) {
        self.environment_changes
            .retain(|_, change| !change.is_saved);
    }

    /// O ambiente escolhido com o que os scripts mudaram.
    fn environment_in(&self, collection: &Collection) -> Result<Environment, ExecuteError> {
        let mut environment = match &self.environment {
            None => Environment::default(),
            Some(name) => collection
                .environment(name)
                .cloned()
                .ok_or_else(|| ExecuteError::UnknownEnvironment(name.clone()))?,
        };
        for ((owner, name), change) in &self.environment_changes {
            if *owner != self.environment {
                continue;
            }
            let values = &mut environment.local_variables;
            match &change.value {
                Some(value) => values.insert(name.clone(), value.clone()),
                None => values.shift_remove(name),
            };
        }
        Ok(environment)
    }

    /// Guarda o que o script definiu. O que não pôde ser gravado vale na sessão e
    /// o motivo vai para `logs`.
    fn keep(&mut self, collection: &Collection, output: &ScriptOutput, logs: &mut Vec<String>) {
        self.runtime.clone_from(&output.runtime);
        self.seen_secrets.extend(output.defined.iter().cloned());
        for (name, value) in &output.environment {
            let is_saved = self.persist_environment
                && match self.save(collection, name, value.as_deref()) {
                    Ok(()) => true,
                    Err(reason) => {
                        logs.push(format!(
                            "a variável \"{name}\" vale só nesta sessão: {reason}"
                        ));
                        false
                    }
                };
            let change = EnvironmentChange {
                value: value.clone(),
                is_saved,
            };
            let key = (self.environment.clone(), name.clone());
            self.environment_changes.insert(key, change);
        }
    }

    fn save(&self, collection: &Collection, name: &str, value: Option<&str>) -> Result<(), String> {
        let Some(environment) = &self.environment else {
            return Err("nenhum ambiente escolhido".to_owned());
        };
        set_local_variable(&collection.root, environment, name, value)
            .map_err(|error| error.to_string())
    }
}

/// Por que a request não saiu.
#[derive(Debug, thiserror::Error)]
pub enum ExecuteError {
    #[error("a request {0} não está na coleção")]
    UnknownRequest(String),
    #[error("o ambiente \"{0}\" não existe")]
    UnknownEnvironment(String),
    #[error(transparent)]
    MissingVariables(#[from] MissingVariables),
    #[error("URL inválida: {0}")]
    InvalidUrl(String),
    #[error("script \"{phase}\": {source}")]
    Script {
        phase: &'static str,
        source: ScriptError,
    },
    #[error(transparent)]
    Http(#[from] HttpError),
}

/// Erro de qualquer etapa vai para `Execution.error`, com o que já aconteceu.
pub async fn execute_request(
    collection: &Collection,
    rel_path: &str,
    session: &mut Session,
) -> Execution {
    let mut execution = Execution {
        path: rel_path.to_owned(),
        name: String::new(),
        request: ResolvedRequest::default(),
        response: None,
        tests: Vec::new(),
        logs: Vec::new(),
        error: None,
        external_file: None,
    };
    if let Err(error) = execute_steps(collection, session, &mut execution).await {
        execution.error = Some(error.to_string());
        if let ExecuteError::Http(HttpError::ExternalFile { path }) = error {
            execution.external_file = Some(path);
        }
    }
    execution
}

async fn execute_steps(
    collection: &Collection,
    session: &mut Session,
    execution: &mut Execution,
) -> Result<(), ExecuteError> {
    let unknown = || ExecuteError::UnknownRequest(execution.path.clone());
    let node = collection.request(&execution.path).ok_or_else(unknown)?;
    let inherited = collection.inherited(&execution.path).ok_or_else(unknown)?;
    execution.name.clone_from(&node.request.name);

    let mut request = node.request.clone();
    for source in inherited.before {
        let seen = ResolvedRequest {
            method: request.method,
            url: request.url,
            headers: request.headers,
            body: request.body,
        };
        let step = ScriptStep {
            phase: "antes",
            source,
            request: seen,
            response: None,
        };
        let changed = step.run(collection, session, execution).await?;
        request.method = changed.method;
        request.url = changed.url;
        request.headers = changed.headers;
        request.body = changed.body;
    }

    let scope = scope_for(collection, session)?;
    session.remember_resolved_secrets(collection, &scope);
    execution.request = resolve(&request, inherited.auth, &scope)?;
    let options = send_options(collection, session);
    let settings = &collection.manifest.settings;
    let response = http::send(&execution.request, settings, &options, &session.client).await?;
    execution.logs.extend(response.spool_failure.clone());
    let seen = (!inherited.after.is_empty()).then(|| ScriptResponse::from(&response));
    execution.response = Some(response);

    for source in inherited.after {
        let step = ScriptStep {
            phase: "depois",
            source,
            request: execution.request.clone(),
            response: seen.clone(),
        };
        step.run(collection, session, execution).await?;
    }
    Ok(())
}

struct ScriptStep<'a> {
    phase: &'static str,
    source: &'a str,
    request: ResolvedRequest,
    response: Option<ScriptResponse>,
}

impl ScriptStep<'_> {
    /// Devolve a request como o script a deixou.
    async fn run(
        self,
        collection: &Collection,
        session: &mut Session,
        execution: &mut Execution,
    ) -> Result<ResolvedRequest, ExecuteError> {
        let input = ScriptInput {
            request_name: execution.name.clone(),
            request: self.request,
            response: self.response,
            collection: collection.manifest.variables.clone(),
            environment: session.environment_in(collection)?,
            runtime: session.runtime.clone(),
            overrides: session.overrides.clone(),
        };
        let phase = self.phase;
        let output = run_in_thread(self.source.to_owned(), input)
            .await
            .map_err(|source| ExecuteError::Script { phase, source })?;
        session.keep(collection, &output, &mut execution.logs);
        execution.tests.extend(output.tests);
        execution.logs.extend(output.logs);
        match output.error {
            Some(source) => Err(ExecuteError::Script { phase, source }),
            None => Ok(output.request),
        }
    }
}

/// Roda o script fora das threads que atendem o app e desiste dele se não volta.
///
/// ponytail: o QuickJS não interrompe uma função dele mesmo, como `join` numa lista
/// de 4 bilhões; a thread abandonada gasta um núcleo até acabar. Um processo por
/// script, que dá para matar, se isso aparecer fora de coleção maliciosa.
async fn run_in_thread(source: String, input: ScriptInput) -> Result<ScriptOutput, ScriptError> {
    let limits = ScriptLimits::default();
    let (sender, receiver) = oneshot::channel();
    thread::Builder::new()
        .name("script".to_owned())
        .spawn(move || {
            // Sem ninguém esperando, o envio foi cancelado.
            let _ = sender.send(run_script(&source, &input, limits));
        })
        .map_err(|error| ScriptError::Engine(error.to_string()))?;
    let wait = Duration::from_millis(limits.time_ms) + SCRIPT_GRACE;
    match tokio::time::timeout(wait, receiver).await {
        Ok(Ok(output)) => Ok(output),
        Ok(Err(_)) => Err(ScriptError::Engine("a thread do script caiu".to_owned())),
        Err(_) => Err(ScriptError::Timeout(limits.time_ms)),
    }
}

/// Nem tudo pode rodar, então nada foi enviado.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{}", reasons.join("; "))]
pub struct RunRefused {
    pub reasons: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct RunSummary {
    /// Quantas havia para rodar.
    pub requests: usize,
    /// Menor que `requests` quando `on_result` mandou parar.
    pub executed: usize,
    /// As que deram erro ou têm teste que falhou.
    pub failed: usize,
    pub tests: usize,
    pub tests_failed: usize,
}

/// Roda a coleção, ou uma pasta dela, na ordem da barra lateral e com a mesma sessão.
/// `on_result` recebe cada resultado e pode mandar parar.
///
/// # Errors
/// Recusa antes do primeiro envio se há arquivo com problema no escopo, pasta ou
/// ambiente que não existe, formato mais novo ou nada para rodar.
pub async fn run_collection(
    collection: &Collection,
    folder: Option<&str>,
    session: &mut Session,
    mut on_result: impl FnMut(&Execution, &Session) -> ControlFlow<()>,
) -> Result<RunSummary, RunRefused> {
    let requests = requests_to_run(collection, folder, session.environment.as_deref())?;
    let mut summary = RunSummary {
        requests: requests.len(),
        ..RunSummary::default()
    };
    for request in requests {
        let execution = execute_request(collection, &request.path, session).await;
        summary.executed += 1;
        summary.failed += usize::from(!execution.passed());
        summary.tests += execution.tests.len();
        summary.tests_failed += execution.tests.iter().filter(|test| !test.passed).count();
        if on_result(&execution, session).is_break() {
            break;
        }
    }
    Ok(summary)
}

fn requests_to_run<'a>(
    collection: &'a Collection,
    folder: Option<&str>,
    environment: Option<&str>,
) -> Result<Vec<&'a RequestNode>, RunRefused> {
    let mut reasons = Vec::new();
    let format = collection.manifest.format;
    if format > FORMAT {
        reasons.push(format!(
            "{MANIFEST_FILE} usa o formato {format}, mais novo que este programa"
        ));
    }
    let problems = collection.problems.iter();
    let problems = problems.filter(|problem| is_in_scope(&problem.path, folder, environment));
    reasons.extend(problems.map(describe));
    if let Some(name) = environment
        && collection.environment(name).is_none()
    {
        reasons.push(format!("o ambiente \"{name}\" não existe"));
    }
    let nodes = match folder {
        None => Some(&collection.children),
        Some(path) => folder_children(&collection.children, path),
    };
    let mut requests = Vec::new();
    match nodes {
        Some(nodes) => collect_requests(nodes, &mut requests),
        None => reasons.push(format!(
            "a pasta \"{}\" não existe",
            folder.unwrap_or_default()
        )),
    }
    if reasons.is_empty() && requests.is_empty() {
        reasons.push("não há nenhuma request para rodar".to_owned());
    }
    if reasons.is_empty() {
        Ok(requests)
    } else {
        Err(RunRefused { reasons })
    }
}

fn describe(problem: &Problem) -> String {
    match problem.line {
        Some(line) => format!("{}, linha {line}: {}", problem.path, problem.message),
        None => format!("{}: {}", problem.path, problem.message),
    }
}

/// O arquivo muda o que vai rodar: as requests pedidas, as pastas acima delas, a
/// coleção e o ambiente usado.
fn is_in_scope(path: &str, folder: Option<&str>, environment: Option<&str>) -> bool {
    if path == MANIFEST_FILE {
        return true;
    }
    if path == GITIGNORE_FILE {
        return false;
    }
    if path.starts_with(&format!("{ENVIRONMENTS_DIR}/")) {
        return environment
            .is_some_and(|name| [public_file(name), local_file(name)].contains(&path.to_owned()));
    }
    let Some(folder) = folder else {
        return true;
    };
    let is_inside = |path: &str, folder: &str| {
        let rest = path.strip_prefix(folder);
        rest.is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
    };
    let described = path.strip_suffix(&format!("/{FOLDER_FILE}"));
    is_inside(path, folder) || described.is_some_and(|parent| is_inside(folder, parent))
}

fn folder_children<'a>(nodes: &'a [Node], path: &str) -> Option<&'a Vec<Node>> {
    nodes.iter().find_map(|node| match node {
        Node::Folder(folder) if folder.path == path => Some(&folder.children),
        Node::Folder(folder) => folder_children(&folder.children, path),
        Node::Request(_) => None,
    })
}

fn collect_requests<'a>(nodes: &'a [Node], requests: &mut Vec<&'a RequestNode>) {
    for node in nodes {
        match node {
            Node::Folder(folder) => collect_requests(&folder.children, requests),
            Node::Request(request) => requests.push(request),
        }
    }
}

/// A request como vai sair: auth herdada, variáveis trocadas e query na URL.
/// Não roda os scripts "antes".
///
/// # Errors
/// Request ou ambiente que não existe, variável sem valor ou URL inválida.
pub fn resolve_request(
    collection: &Collection,
    rel_path: &str,
    session: &Session,
) -> Result<ResolvedRequest, ExecuteError> {
    let unknown = || ExecuteError::UnknownRequest(rel_path.to_owned());
    let node = collection.request(rel_path).ok_or_else(unknown)?;
    let inherited = collection.inherited(rel_path).ok_or_else(unknown)?;
    let scope = scope_for(collection, session)?;
    resolve(&node.request, inherited.auth, &scope)
}

/// O que a sessão permite ao envio e ao comando copiado.
pub fn send_options(collection: &Collection, session: &Session) -> SendOptions {
    SendOptions {
        root: collection.root.clone(),
        allowed_files: session.allowed_files.clone(),
        allow_any_file: session.allow_any_file,
        spool_dir: session.spool_dir.clone(),
    }
}

fn scope_for(collection: &Collection, session: &Session) -> Result<Scope, ExecuteError> {
    let environment = session.environment_in(collection)?;
    Ok(Scope::layered(
        &collection.manifest.variables,
        Some(&environment),
        &session.runtime,
        &session.overrides,
    ))
}

fn resolve(request: &Request, auth: &Auth, scope: &Scope) -> Result<ResolvedRequest, ExecuteError> {
    let mut resolver = Resolver {
        scope,
        missing: MissingVariables::default(),
    };
    let address = resolver.text(&request.url);
    let mut query = resolver.fields(&request.query);
    let mut headers = resolver.fields(&request.headers);
    let body = request.body.as_ref().map(|body| resolver.body(body));
    resolver.auth(auth, &mut headers, &mut query);
    if !resolver.missing.is_empty() {
        return Err(resolver.missing.into());
    }
    // O multipart escreve o próprio Content-Type, com o limite entre as partes.
    if matches!(body, Some(Body::Multipart { .. })) {
        headers.retain(|header| !header.name.eq_ignore_ascii_case("content-type"));
    }
    Ok(ResolvedRequest {
        method: request.method.clone(),
        url: full_url(&address, &query)?,
        headers,
        body,
    })
}

fn full_url(address: &str, query: &[Field]) -> Result<String, ExecuteError> {
    let address = address.trim();
    // `localhost:3000/x` seria lido como o esquema `localhost`. E um `://` mais
    // adiante, como em `?volta=http://…`, não é o esquema deste endereço.
    let has_scheme = address.split_once("://").is_some_and(|(scheme, _)| {
        scheme
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "+-.".contains(c))
    });
    let address = if has_scheme {
        address.to_owned()
    } else {
        format!("http://{address}")
    };
    let mut url =
        Url::parse(&address).map_err(|error| ExecuteError::InvalidUrl(error.to_string()))?;
    if !matches!(url.scheme(), "http" | "https") {
        return Err(ExecuteError::InvalidUrl("use http ou https".to_owned()));
    }
    if !query.is_empty() {
        url.query_pairs_mut()
            .extend_pairs(query.iter().map(|field| (&field.name, &field.value)));
    }
    Ok(url.into())
}

/// Um header escrito à mão ganha do que a auth geraria.
fn add_header(headers: &mut Vec<Field>, name: String, value: String) {
    if !headers
        .iter()
        .any(|header| header.name.eq_ignore_ascii_case(&name))
    {
        headers.push(Field::new(name, value));
    }
}

/// Junta os nomes sem valor da request inteira, para a mensagem sair completa.
struct Resolver<'a> {
    scope: &'a Scope,
    missing: MissingVariables,
}

impl Resolver<'_> {
    fn text(&mut self, text: &str) -> String {
        match interpolate(text, self.scope) {
            Ok(resolved) => resolved,
            Err(error) => {
                self.missing.merge(error);
                String::new()
            }
        }
    }

    fn fields(&mut self, fields: &[Field]) -> Vec<Field> {
        let enabled = fields.iter().filter(|field| !field.disabled);
        enabled
            .map(|field| Field::new(self.text(&field.name), self.text(&field.value)))
            .collect()
    }

    fn body(&mut self, body: &Body) -> Body {
        match body {
            Body::Raw { content_type, text } => Body::Raw {
                content_type: self.text(content_type),
                text: self.text(text),
            },
            Body::Form { fields } => Body::Form {
                fields: self.fields(fields),
            },
            Body::Multipart { parts } => Body::Multipart {
                parts: parts.iter().filter_map(|part| self.part(part)).collect(),
            },
        }
    }

    /// `None` para a parte desligada.
    fn part(&mut self, part: &Part) -> Option<Part> {
        match part {
            Part::Text {
                name,
                value,
                disabled: false,
            } => Some(Part::Text {
                name: self.text(name),
                value: self.text(value),
                disabled: false,
            }),
            Part::File {
                name,
                path,
                content_type,
                disabled: false,
            } => Some(Part::File {
                name: self.text(name),
                path: self.text(path),
                content_type: content_type.as_ref().map(|value| self.text(value)),
                disabled: false,
            }),
            Part::Text { .. } | Part::File { .. } => None,
        }
    }

    fn auth(&mut self, auth: &Auth, headers: &mut Vec<Field>, query: &mut Vec<Field>) {
        const AUTHORIZATION: &str = "Authorization";
        match auth {
            Auth::Inherit | Auth::None => {}
            Auth::Basic { username, password } => {
                let pair = format!("{}:{}", self.text(username), self.text(password));
                let value = format!("Basic {}", STANDARD.encode(pair));
                add_header(headers, AUTHORIZATION.to_owned(), value);
            }
            Auth::Bearer { token } => {
                let value = format!("Bearer {}", self.text(token));
                add_header(headers, AUTHORIZATION.to_owned(), value);
            }
            Auth::ApiKey { name, value, place } => {
                let (name, value) = (self.text(name), self.text(value));
                match place {
                    ApiKeyPlace::Header => add_header(headers, name, value),
                    ApiKeyPlace::Query => query.push(Field::new(name, value)),
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Settings;

    #[test]
    fn missing_variables_of_the_whole_request_are_listed() {
        let request = Request {
            url: "{{base}}/x".to_owned(),
            headers: vec![Field::new("a", "{{token}}"), Field::new("b", "{{base}}")],
            ..Request::default()
        };
        let error = resolve(&request, &Auth::None, &Scope::default()).unwrap_err();
        assert_eq!(error.to_string(), "variáveis sem valor: base, token");
    }

    #[tokio::test]
    async fn sends_query_and_enabled_headers_and_overrides_win() {
        let mut collection = Collection::default();
        collection.manifest.variables = Variables::from([("v".into(), "fraca".into())]);
        let off = Field {
            disabled: true,
            ..Field::new("x-desligado", "1")
        };
        collection.children = vec![crate::model::Node::Request(crate::model::RequestNode {
            path: "a.yaml".to_owned(),
            lossy: false,
            request: Request {
                method: "GET".to_owned(),
                url: format!("{}/eco", crate::test_support::echo_server()),
                query: vec![Field::new("v", "{{v}} & cia")],
                headers: vec![Field::new("x-ligado", "sim"), off],
                ..Request::default()
            },
        })];
        let mut session = Session::new(http::build_client(&Settings::default()).unwrap());
        session.overrides = Variables::from([("v".into(), "forte".into())]);

        let execution = execute_request(&collection, "a.yaml", &mut session).await;

        let response = execution.response.expect("sem resposta");
        let echo: serde_json::Value = serde_json::from_slice(&response.body).unwrap();
        assert_eq!(echo["query"], serde_json::json!([["v", "forte & cia"]]));
        assert_eq!(echo["headers"]["x-ligado"], "sim");
        assert!(echo["headers"].get("x-desligado").is_none());
    }
}
