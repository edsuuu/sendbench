//! Relatórios do `requisita run`: texto e JSON, sem headers, sem corpos e sem segredos.

use std::cmp::Reverse;
use std::collections::HashSet;

use requisita_core::execute::RunSummary;
use requisita_core::model::{Collection, Execution, Field, TestResult};
use requisita_core::store::GITIGNORE_FILE;
use serde::Serialize;
use url::{Position, Url};

const HIDDEN: &str = "***";
/// Mascarar `1` ou `a` estragaria o relatório sem proteger nada.
const MIN_SECRET_CHARS: usize = 4;
/// Uma mensagem de teste pode citar o corpo inteiro da resposta.
const MAX_TEXT_CHARS: usize = 1000;

/// Não impede o envio: a pasta pode ser só de leitura, como num CI.
pub fn warn_unprotected_secrets(collection: &Collection) {
    let mut problems = collection.problems.iter();
    if let Some(problem) = problems.find(|problem| problem.path == GITIGNORE_FILE) {
        eprintln!("aviso: {}: {}", problem.path, problem.message);
    }
}

/// Troca por `***` tudo o que já se sabe que é segredo.
#[derive(Default)]
pub struct Mask {
    secrets: HashSet<String>,
    /// Cada segredo nas formas em que pode aparecer, do texto mais longo para o
    /// mais curto: um segredo pode ser o começo de outro.
    forms: Vec<String>,
}

impl Mask {
    pub fn add<'a>(&mut self, secrets: impl Iterator<Item = &'a str>) {
        for secret in secrets {
            let secret = secret.trim();
            let is_long = secret.chars().count() >= MIN_SECRET_CHARS;
            if is_long && self.secrets.insert(secret.to_owned()) {
                self.forms.extend(forms_of(secret));
            }
        }
        self.forms
            .sort_by(|a, b| (Reverse(a.len()), a).cmp(&(Reverse(b.len()), b)));
        self.forms.dedup();
    }

    /// Credenciais da request e da resposta que um script pode ter mostrado.
    pub fn add_credentials(&mut self, execution: &Execution) {
        let named = |headers: &[Field], names: &[&str]| -> Vec<String> {
            let is_named = |header: &&Field| {
                let mut names = names.iter();
                names.any(|name| header.name.eq_ignore_ascii_case(name))
            };
            let headers = headers.iter().filter(is_named);
            headers.map(|header| header.value.clone()).collect()
        };
        let sent = &execution.request.headers;
        for value in named(sent, &["authorization", "proxy-authorization"]) {
            let credential = value.split_once(' ').map(|(_, credential)| credential);
            self.add([value.as_str()].into_iter().chain(credential));
        }
        let mut cookies = named(sent, &["cookie"]);
        if let Some(response) = &execution.response {
            cookies.extend(named(&response.headers, &["set-cookie"]));
        }
        for cookie in cookies {
            let pairs = cookie.split(';').filter_map(|pair| pair.split_once('='));
            let is_value = |name: &str| !COOKIE_ATTRIBUTES.contains(&&*name.trim().to_lowercase());
            let values = pairs.filter(|(name, _)| is_value(name));
            self.add([cookie.as_str()].into_iter().chain(values.map(|(_, v)| v)));
        }
    }

    /// A URL sem segredo, usuário, senha, valores da query e fragmento.
    ///
    /// Os segredos são procurados na URL inteira, como foi enviada: um deles pode ir
    /// do caminho até a query, e com a query já escondida não seria achado.
    fn url(&self, address: &str) -> String {
        let Ok(url) = Url::parse(address) else {
            return HIDDEN.to_owned();
        };
        let address = url.as_str();
        let mut hidden = vec![false; address.len()];
        for form in &self.forms {
            for (start, found) in address.match_indices(form.as_str()) {
                hidden[start..start + found.len()].fill(true);
            }
        }
        let offset = |position: Position| url[..position].len();
        hidden[offset(Position::BeforeUsername)..offset(Position::AfterPassword)].fill(true);
        hidden[offset(Position::BeforeFragment)..].fill(true);
        let mut start = offset(Position::BeforeQuery);
        for pair in url[Position::BeforeQuery..Position::AfterQuery].split('&') {
            let end = start + pair.len();
            let value = pair.find('=').map_or(start, |equals| start + equals + 1);
            hidden[value..end].fill(true);
            start = end + 1;
        }

        let mut shown = String::new();
        for (index, character) in address.char_indices() {
            if !hidden[index] {
                shown.push(character);
            } else if index == 0 || !hidden[index - 1] {
                shown += HIDDEN;
            }
        }
        self.text(&shown)
    }

    pub fn text(&self, text: &str) -> String {
        let mut text = text.to_owned();
        for form in &self.forms {
            if text.contains(form) {
                text = text.replace(form, HIDDEN);
            }
        }
        // Só depois da máscara: cortado antes, meio segredo passaria.
        if text.chars().count() > MAX_TEXT_CHARS {
            text = text.chars().take(MAX_TEXT_CHARS).collect::<String>() + "…";
        }
        // O texto pode vir da resposta e não pode comandar o terminal.
        let is_command = |c: char| c.is_control() && c != '\n' && c != '\t';
        text.replace(is_command, "\u{fffd}")
    }
}

/// Partes de `Set-Cookie` que não são segredo.
const COOKIE_ATTRIBUTES: &[&str] = &[
    "path", "domain", "expires", "max-age", "samesite", "priority",
];

/// O segredo como está e como fica dentro de URL, de JSON e de mensagem do chai.
fn forms_of(secret: &str) -> Vec<String> {
    let mut forms = vec![secret.to_owned(), secret.to_lowercase()];
    if let Ok(mut url) = Url::parse("http://a") {
        url.set_path(secret);
        forms.push(url.path().trim_start_matches('/').to_owned());
        url.query_pairs_mut().append_pair("", secret);
        let query = url.query().unwrap_or_default();
        forms.push(query.trim_start_matches('=').to_owned());
    }
    let json = serde_json::Value::from(secret).to_string();
    forms.push(json[1..json.len() - 1].to_owned());
    let quoted = [("\n", "\\n"), ("\r", "\\r"), ("\t", "\\t"), ("'", "\\'")];
    let quoted = quoted.iter();
    forms.push(quoted.fold(secret.to_owned(), |text, (from, to)| text.replace(from, to)));
    forms.extend(sent_forms(secret));
    forms.retain(|form| form.chars().count() >= MIN_SECRET_CHARS);
    forms
}

/// O segredo que é uma URL, ou o fim de uma, como sai no envio: host em minúsculas,
/// sem a porta padrão, com `..` resolvido e com o caminho e a query codificados.
fn sent_forms(secret: &str) -> Vec<String> {
    let mut forms = Vec::new();
    for before in ["", "http://", "https://", "http://a/"] {
        let Ok(mut url) = Url::parse(&format!("{before}{secret}")) else {
            continue;
        };
        let sent = |url: &Url| {
            let address = url.as_str().strip_prefix(before)?;
            // `Url` põe uma barra depois do host, e ela não é do segredo.
            let address = address.strip_suffix('/').unwrap_or(address);
            Some(address.to_owned())
        };
        forms.extend(sent(&url));
        // A query da request entra antes do fragmento e separa os dois.
        if url.fragment().is_some() {
            url.set_fragment(None);
            // Sem barra é senha com `#`, e o começo dela não é um endereço.
            forms.extend(sent(&url).filter(|address| address.contains('/')));
        }
    }
    forms
}

/// O que se conta de uma request. Headers e corpos nem entram aqui.
#[derive(Serialize)]
pub struct RequestReport {
    path: String,
    name: String,
    passed: bool,
    /// `None` quando a request não chegou a ser montada.
    method: Option<String>,
    url: Option<String>,
    status: Option<u16>,
    elapsed_ms: Option<u64>,
    size_bytes: Option<u64>,
    tests: Vec<TestResult>,
    logs: Vec<String>,
    error: Option<String>,
}

impl RequestReport {
    /// Ainda com a URL inteira e os segredos: falta [`Self::masked`].
    pub fn new(execution: &Execution) -> Self {
        let request = Some(&execution.request).filter(|request| !request.url.is_empty());
        let response = execution.response.as_ref();
        let error = execution.error.as_ref().map(|error| {
            if execution.external_file.is_some() {
                format!("{error}; use --allow-external-files para enviar")
            } else {
                error.clone()
            }
        });
        Self {
            path: execution.path.clone(),
            name: execution.name.clone(),
            passed: execution.passed(),
            method: request.map(|request| request.method.clone()),
            url: request.map(|request| request.url.clone()),
            status: response.map(|response| response.status),
            elapsed_ms: response.map(|response| response.elapsed_ms),
            size_bytes: response.map(|response| response.size_bytes),
            tests: execution.tests.clone(),
            logs: execution.logs.clone(),
            error,
        }
    }

    pub fn masked(mut self, mask: &Mask) -> Self {
        self.url = self.url.map(|url| mask.url(&url));
        for test in &mut self.tests {
            test.name = mask.text(&test.name);
            test.message = test.message.as_deref().map(|message| mask.text(message));
        }
        for log in &mut self.logs {
            *log = mask.text(log);
        }
        self.error = self.error.map(|error| mask.text(&error));
        self
    }

    pub fn to_text(&self) -> String {
        let mut text = format!("{}  {}\n", self.path, self.name);
        if let (Some(method), Some(url)) = (&self.method, &self.url) {
            text += &format!("  {method} {url}\n");
        }
        if let (Some(status), Some(ms), Some(size)) =
            (self.status, self.elapsed_ms, self.size_bytes)
        {
            text += &format!("  {status}  {ms} ms  {size} bytes\n");
        }
        text + &self.details()
    }

    /// Testes, logs e erro, uma linha cada.
    pub fn details(&self) -> String {
        let mut text = String::new();
        let mut line = |label: &str, value: &str| {
            let value = value.replace('\n', "\n          ");
            text += &format!("  {label:<6}  {value}\n");
        };
        for test in &self.tests {
            match &test.message {
                None => line("passou", &test.name),
                Some(message) => line("falhou", &format!("{}: {message}", test.name)),
            }
        }
        for log in &self.logs {
            line("log", log);
        }
        if let Some(error) = &self.error {
            line("erro", error);
        }
        text
    }
}

pub fn summary_text(summary: &RunSummary) -> String {
    let mut text = format!(
        "requests: {}, com falha: {}",
        summary.requests, summary.failed
    );
    let skipped = summary.requests - summary.executed;
    if skipped > 0 {
        text += &format!(", não rodaram: {skipped}");
    }
    text + &format!(
        "\ntestes: {}, com falha: {}\n",
        summary.tests, summary.tests_failed
    )
}

#[derive(Serialize)]
pub struct RunReport<'a> {
    pub collection: &'a str,
    pub requests: Vec<RequestReport>,
    pub summary: RunSummary,
}
