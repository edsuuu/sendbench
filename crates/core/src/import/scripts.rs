//! Aponta num script importado o que vai falhar aqui.
//!
//! O texto é lido como está, com comentários e strings: entender o JavaScript
//! pediria um parser, e aviso sobrando custa menos que aviso faltando.
//!
//! ponytail: não segue apelido (`const p = pm; p.globals`) nem nome montado em
//! tempo de execução; nesses o script ainda falha ao rodar, com o nome do que
//! falta. Um parser de JavaScript resolveria.

use std::collections::HashSet;

use crate::script::SUPPORTED_API;

/// Globais do Postman, antigas ou de biblioteca, que não existem no sandbox.
const MISSING_GLOBALS: &[&str] = &[
    "responseBody",
    "responseCode",
    "atob",
    "btoa",
    "Buffer",
    "URLSearchParams",
    "CryptoJS",
    "xml2Json",
    "tv4",
    "cheerio",
];

/// Quanto se lê depois de cada palavra, para o tempo não crescer com o quadrado do script.
///
/// ponytail: nome de teste maior que isso esconde o aviso de `done`; o parser resolveria.
const LOOKAHEAD_BYTES: usize = 512;

/// Um aviso por problema, sem repetir.
pub(super) fn check(source: &str) -> Vec<String> {
    let declared = declared_names(source);
    let mut warnings = Vec::new();
    for (start, word) in words(source) {
        let before = source[..start].trim_end();
        let has_dot = before.ends_with('.') && !before.ends_with("..");
        // O ponto que fecha a frase de um comentário `//` não faz da linha seguinte um membro.
        // A linha do ponto se lê por último: numa biblioteca minificada ela é o script inteiro.
        let is_after_comment = has_dot
            && source[before.len()..start].contains('\n')
            && before
                .lines()
                .next_back()
                .is_some_and(|line| line.contains("//"));
        let is_member = has_dot && !is_after_comment;
        let after = &source[start + word.len()..];
        let after = &after[..after.floor_char_boundary(LOOKAHEAD_BYTES)];
        let is_call = after.trim_start().starts_with('(');
        let warning = match word {
            "pm" | "insomnia" | "postman" if !is_member => check_member(word, after),
            "async" | "await" | "Promise" => Some(format!(
                "código assíncrono (`{word}`) não é suportado; o script vai falhar"
            )),
            "then" if has_dot && is_call => {
                Some("`.then(` é assíncrono e não é suportado; o script vai falhar".to_owned())
            }
            "require" if !is_member && is_call => {
                Some("`require(` não existe no Requisita".to_owned())
            }
            "setTimeout" | "setInterval" | "queueMicrotask" => {
                Some(format!("`{word}` não existe no Requisita"))
            }
            "tests" if !is_member && after.starts_with('[') => {
                Some("`tests[` é a API antiga do Postman; use `pm.test`".to_owned())
            }
            // `_` é o lodash do Postman.
            word if !is_member
                && (MISSING_GLOBALS.contains(&word) || word == "_" && after.starts_with('.'))
                && !declared.contains(word) =>
            {
                Some(format!("`{word}` não existe no Requisita"))
            }
            _ => None,
        };
        if let Some(warning) = warning
            && !warnings.contains(&warning)
        {
            warnings.push(warning);
        }
    }
    warnings
}

fn is_word(letter: char) -> bool {
    letter.is_alphanumeric() || letter == '_' || letter == '$'
}

fn words(source: &str) -> impl Iterator<Item = (usize, &str)> {
    source
        .split(|letter| !is_word(letter))
        .filter(|word| !word.is_empty())
        // Cada pedaço é um trecho do próprio `source`: a diferença é a posição dele.
        .map(|word| (word.as_ptr() as usize - source.as_ptr() as usize, word))
}

/// Os nomes que o próprio script declara.
fn declared_names(source: &str) -> HashSet<&str> {
    let keywords = words(source);
    let names = words(source).skip(1);
    keywords
        .zip(names)
        .filter(|((_, keyword), _)| ["const", "let", "var", "function"].contains(keyword))
        .map(|(_, (_, name))| name)
        .collect()
}

/// Os nomes encadeados depois de `pm`, em `.a?.b['c']`, e o que sobra do texto.
fn chain(mut rest: &str) -> (Vec<&str>, &str) {
    let mut members = Vec::new();
    loop {
        let trimmed = rest.trim_start();
        let dot = trimmed
            .strip_prefix("?.")
            .or_else(|| trimmed.strip_prefix('.'));
        if let Some(after) = dot {
            let after = after.trim_start();
            let length = after.find(|c| !is_word(c)).unwrap_or(after.len());
            if length == 0 {
                return (members, rest);
            }
            members.push(&after[..length]);
            rest = &after[length..];
        } else if let Some((name, after)) = bracket(trimmed) {
            members.push(name);
            rest = after;
        } else {
            return (members, rest);
        }
    }
}

/// `['nome']` ou `["nome"]`.
fn bracket(text: &str) -> Option<(&str, &str)> {
    let inside = text.strip_prefix('[')?.trim_start();
    let quote = inside.chars().next().filter(|c| "'\"".contains(*c))?;
    let (name, after) = inside[1..].split_once(quote)?;
    Some((name, after.trim_start().strip_prefix(']')?))
}

fn check_member(root: &str, after: &str) -> Option<String> {
    let (members, rest) = chain(after);
    let path = members.join(".");
    let unsupported = || Some(format!("`{root}.{path}` não existe no Requisita"));
    if root == "postman" {
        return unsupported();
    }
    if members.is_empty() {
        return None;
    }
    let is_under = |path: &str, parent: &str| {
        let rest = path.strip_prefix(parent);
        rest.is_some_and(|rest| rest.starts_with('.'))
    };
    let known = SUPPORTED_API
        .iter()
        .find(|entry| **entry == path || is_under(&path, entry));
    let Some(&known) = known else {
        // `const ambiente = pm.environment` é só o objeto.
        let is_object = SUPPORTED_API.iter().any(|entry| is_under(entry, &path));
        return if is_object { None } else { unsupported() };
    };
    let is_extended = known != path;
    let statement = rest.split(['\n', ';']).next().unwrap_or_default();
    match known {
        "test" if is_extended => unsupported(),
        "test" if takes_parameter(rest) => Some(format!(
            "`{root}.test` com parâmetro (`done`) é assíncrono: o teste vai falhar"
        )),
        "request.url" | "request.body" if is_extended => Some(format!(
            "`{root}.{path}`: no Requisita `{root}.{known}` é texto, não o objeto do Postman"
        )),
        "response.status" if statement.contains(['"', '\'', '`']) => Some(format!(
            "`{root}.response.status` é o número (200), não o texto (\"OK\")"
        )),
        "response.size" if rest.trim_start().starts_with('(') => Some(format!(
            "`{root}.response.size` é o número de bytes, não uma função"
        )),
        _ => None,
    }
}

/// Se a função passada a `test(nome, função)` declara parâmetro.
fn takes_parameter(call: &str) -> bool {
    let Some(callback) = second_argument(call) else {
        return false;
    };
    let callback = callback.trim_start();
    let parameters = if let Some(function) = callback.strip_prefix("function") {
        let open = function.split_once('(');
        open.and_then(|(_, rest)| rest.split_once(')'))
            .map(|(parameters, _)| parameters)
    } else if let Some(arrow) = callback.strip_prefix('(') {
        arrow
            .split_once(')')
            .filter(|(_, rest)| rest.trim_start().starts_with("=>"))
            .map(|(parameters, _)| parameters)
    } else {
        let length = callback.find(|c| !is_word(c)).unwrap_or(callback.len());
        let (name, rest) = callback.split_at(length);
        rest.trim_start().starts_with("=>").then_some(name)
    };
    parameters.is_some_and(|parameters| !parameters.trim().is_empty())
}

/// O que vem depois da primeira vírgula solta de uma chamada que começa em `(`.
fn second_argument(call: &str) -> Option<&str> {
    let inside = call.trim_start().strip_prefix('(')?;
    let mut depth = 0_usize;
    let mut quote = None;
    let mut is_escaped = false;
    for (index, letter) in inside.char_indices() {
        if let Some(open) = quote {
            if letter == open && !is_escaped {
                quote = None;
            }
            is_escaped = letter == '\\' && !is_escaped;
            continue;
        }
        match letter {
            '"' | '\'' | '`' => quote = Some(letter),
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => depth = depth.checked_sub(1)?,
            ',' if depth == 0 => return Some(&inside[index + 1..]),
            _ => {}
        }
    }
    None
}
