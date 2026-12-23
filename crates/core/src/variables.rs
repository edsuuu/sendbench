//! Troca `{{nome}}` pelo valor. Não lê disco nem o ambiente do processo.

use std::ffi::OsString;
use std::hash::{BuildHasher, Hasher, RandomState};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::model::{Environment, Variables};

const ENV_PREFIX: &str = "SENDBENCH_VAR_";
/// Quantas variáveis uma dentro da outra.
const MAX_DEPTH: usize = 10;
/// Trocas por texto. Sem teto, dez níveis com dez citações cada travam o envio.
const MAX_REPLACEMENTS: usize = 100_000;

/// Variáveis visíveis para uma request. A última camada posta ganha.
#[derive(Debug, Clone, Default)]
pub struct Scope {
    values: Variables,
}

impl Scope {
    /// Da mais fraca para a mais forte: coleção, ambiente, `*.local.yaml`,
    /// definidas por script, `SENDBENCH_VAR_<nome>` e `--var`.
    pub fn layered(
        collection: &Variables,
        environment: Option<&Environment>,
        runtime: &Variables,
        overrides: &Variables,
    ) -> Self {
        let mut scope = Self::default();
        scope.push(collection);
        if let Some(environment) = environment {
            scope.push(&environment.variables);
            scope.push(&environment.local_variables);
        }
        scope.push(runtime);
        scope.push(overrides);
        scope
    }

    pub fn push(&mut self, layer: &Variables) {
        self.values.extend(layer.clone());
    }
}

/// Por que o texto não pôde ser resolvido. Cada nome aparece uma vez.
#[derive(Debug, Clone, Default, PartialEq, Eq, thiserror::Error)]
#[error("{}", self.describe())]
pub struct MissingVariables {
    /// Sem valor em nenhuma camada.
    pub names: Vec<String>,
    /// Citam a si mesmas ou passam de dez níveis.
    pub cyclic: Vec<String>,
}

impl MissingVariables {
    pub fn is_empty(&self) -> bool {
        self.names.is_empty() && self.cyclic.is_empty()
    }

    pub fn merge(&mut self, other: Self) {
        for name in other.names {
            add_once(&mut self.names, &name);
        }
        for name in other.cyclic {
            add_once(&mut self.cyclic, &name);
        }
    }

    fn describe(&self) -> String {
        let mut parts = Vec::new();
        if !self.names.is_empty() {
            parts.push(format!("variáveis sem valor: {}", self.names.join(", ")));
        }
        if !self.cyclic.is_empty() {
            let names = self.cyclic.join(", ");
            parts.push(format!(
                "variáveis em ciclo ou com mais de {MAX_DEPTH} níveis: {names}"
            ));
        }
        parts.join("; ")
    }
}

fn add_once(names: &mut Vec<String>, name: &str) {
    if !names.iter().any(|known| known == name) {
        names.push(name.to_owned());
    }
}

/// # Errors
/// Devolve todos os nomes sem valor ou em ciclo, uma vez cada.
pub fn interpolate(text: &str, scope: &Scope) -> Result<String, MissingVariables> {
    interpolate_with(text, scope, dynamic)
}

/// Os trechos que se repetem a cada uso: o texto resolvido, partido onde há
/// variável dinâmica, que dá outro valor na próxima troca.
///
/// # Errors
/// Os mesmos de [`interpolate`].
pub fn interpolate_fixed(text: &str, scope: &Scope) -> Result<Vec<String>, MissingVariables> {
    const CUT: &str = "\0";
    let cut = |name: &str| dynamic(name).map(|_| CUT.to_owned());
    let resolved = interpolate_with(text, scope, cut)?;
    Ok(resolved.split(CUT).map(str::to_owned).collect())
}

fn interpolate_with(
    text: &str,
    scope: &Scope,
    dynamic: fn(&str) -> Option<String>,
) -> Result<String, MissingVariables> {
    let mut expansion = Expansion {
        scope,
        dynamic,
        output: String::with_capacity(text.len()),
        open: Vec::new(),
        replacements: 0,
        failed: MissingVariables::default(),
    };
    expansion.expand(text);
    if expansion.failed.is_empty() {
        Ok(expansion.output)
    } else {
        Err(expansion.failed)
    }
}

struct Expansion<'a> {
    scope: &'a Scope,
    dynamic: fn(&str) -> Option<String>,
    output: String,
    /// Variáveis sendo trocadas agora, da mais externa para a mais interna.
    open: Vec<&'a str>,
    replacements: usize,
    failed: MissingVariables,
}

impl<'a> Expansion<'a> {
    fn expand(&mut self, text: &str) {
        let mut rest = text;
        while let Some((before, after)) = rest.split_once("{{") {
            self.output.push_str(before);
            let Some((name, tail)) = after.split_once("}}") else {
                self.output.push_str("{{");
                rest = after;
                break;
            };
            self.replace(name.trim());
            rest = tail;
        }
        self.output.push_str(rest);
    }

    fn replace(&mut self, name: &str) {
        if let Some(value) = (self.dynamic)(name) {
            self.output.push_str(&value);
            return;
        }
        let Some((name, value)) = self.scope.values.get_key_value(name) else {
            add_once(&mut self.failed.names, name);
            return;
        };
        self.replacements += 1;
        let is_cyclic = self.open.contains(&name.as_str());
        if is_cyclic || self.open.len() == MAX_DEPTH || self.replacements > MAX_REPLACEMENTS {
            add_once(&mut self.failed.cyclic, name);
            return;
        }
        self.open.push(name);
        self.expand(value);
        self.open.pop();
    }
}

/// Valor novo a cada uso. `None` se o nome não é de variável dinâmica.
fn dynamic(name: &str) -> Option<String> {
    match name {
        "$uuid" => Some(uuid_v4()),
        "$timestamp" => Some(now().as_secs().to_string()),
        "$isoTimestamp" => Some(iso_timestamp(now().as_millis())),
        "$randomInt" => Some((random() % 1001).to_string()),
        _ => None,
    }
}

fn now() -> std::time::Duration {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
}

/// ponytail: aleatório da biblioteca padrão, bom para dado de teste e não para
/// segredo; trocar por `getrandom` se alguém precisar disso.
fn random() -> u64 {
    RandomState::new().build_hasher().finish()
}

fn uuid_v4() -> String {
    let (high, low) = (random(), random());
    format!(
        "{:08x}-{:04x}-4{:03x}-{:04x}-{:012x}",
        high >> 32,
        (high >> 16) & 0xffff,
        high & 0xfff,
        (low >> 48) & 0x3fff | 0x8000,
        low & 0xffff_ffff_ffff
    )
}

/// `2026-12-22T10:20:30.123Z`. A data sai do algoritmo `civil_from_days`, de Howard Hinnant.
fn iso_timestamp(millis: u128) -> String {
    let (days, millis) = (millis / 86_400_000, millis % 86_400_000);
    let shifted = days + 719_468;
    let (era, day_of_era) = (shifted / 146_097, shifted % 146_097);
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let shifted_month = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * shifted_month + 2) / 5 + 1;
    let month = if shifted_month < 10 {
        shifted_month + 3
    } else {
        shifted_month - 9
    };
    let year = era * 400 + year_of_era + u128::from(month <= 2);
    let (seconds, millis) = (millis / 1000, millis % 1000);
    let (hour, minute, second) = (seconds / 3600, seconds / 60 % 60, seconds % 60);
    format!("{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}.{millis:03}Z")
}

/// Separa as variáveis `SENDBENCH_VAR_<nome>` do ambiente do processo.
pub fn overrides_from_env(env: impl Iterator<Item = (OsString, OsString)>) -> Variables {
    env.filter_map(|(key, value)| {
        let key = key.into_string().ok()?;
        let name = key.strip_prefix(ENV_PREFIX)?;
        Some((name.to_owned(), value.into_string().ok()?))
    })
    .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scope(values: &[(&str, &str)]) -> Scope {
        let mut scope = Scope::default();
        let layer = values.iter().map(|(k, v)| (k.to_string(), v.to_string()));
        scope.push(&layer.collect());
        scope
    }

    #[test]
    fn replaces_names_with_or_without_spaces() {
        let scope = scope(&[("base", "http://a"), ("id", "7")]);
        let text = interpolate("{{base}}/x/{{ id }}?t={{id}}", &scope).unwrap();
        assert_eq!(text, "http://a/x/7?t=7");
    }

    #[test]
    fn missing_lists_each_name_once() {
        let missing = interpolate("{{a}}{{b}}{{a}}", &Scope::default()).unwrap_err();
        assert_eq!(missing.names, ["a", "b"]);
    }

    #[test]
    fn iso_timestamp_matches_known_dates() {
        let cases = [
            (0, "1970-01-01T00:00:00.000Z"),
            (951_782_400_000, "2000-02-29T00:00:00.000Z"),
            (1_709_251_199_999, "2024-02-29T23:59:59.999Z"),
            (1_735_689_600_000, "2025-01-01T00:00:00.000Z"),
        ];
        for (millis, text) in cases {
            assert_eq!(iso_timestamp(millis), text);
        }
    }

    #[test]
    fn unclosed_braces_stay_as_text() {
        let text = interpolate("a {{ b", &Scope::default()).unwrap();
        assert_eq!(text, "a {{ b");
    }

    #[test]
    fn env_overrides_keep_only_the_prefix() {
        let env = [("SENDBENCH_VAR_base", "x"), ("PATH", "y")];
        let env = env.into_iter().map(|(k, v)| (k.into(), v.into()));
        assert_eq!(
            overrides_from_env(env),
            Variables::from([("base".into(), "x".into())])
        );
    }
}
