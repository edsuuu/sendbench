//! Coleção do Insomnia em YAML v5.

use serde_json::{Map, Value, json};

use super::{
    ImportError, Imported, Notes, Source, add_environment, fill_path, label, list_at,
    replace_between, scalar, text_at,
};
use crate::model::{
    ApiKeyPlace, Auth, Body, Collection, Environment, Field, Folder, FolderNode, Manifest, Node,
    Part, Request, RequestNode, Variables,
};

/// Um documento de design também traz a coleção de requests.
const TYPES: &[&str] = &["collection.insomnia.rest/5.0", "spec.insomnia.rest/5.0"];
/// O que o export traz no lugar de um segredo que não saiu da máquina.
const MASKED: &str = "••••••";

pub(super) fn convert(document: &Value) -> Result<Imported, ImportError> {
    let kind = text_at(document, "type");
    if !TYPES.contains(&kind) {
        return Err(ImportError::Unknown(format!(
            " (o tipo \"{kind}\" do Insomnia não é importado)"
        )));
    }
    Ok(Converter::default().collection(document))
}

#[derive(Default)]
struct Converter {
    notes: Notes,
    /// O item que está sendo convertido, para os avisos.
    item: String,
}

impl Converter {
    fn warn(&mut self, message: impl Into<String>) {
        self.notes.add(&self.item, message);
    }

    /// Texto que o envio vai interpolar: `{{ _.nome }}` vira `{{nome}}`.
    fn text(&mut self, value: &Value) -> String {
        let text = replace_between(&scalar(value), "{{", "}}", |expression| {
            let name = variable_name(expression);
            if name.contains(['|', '(', ')', '[', ']', '\'', '"']) {
                self.warn(format!(
                    "a expressão {{{{{expression}}}}} não foi convertida"
                ));
                return None;
            }
            Some(format!("{{{{{name}}}}}"))
        });
        // A tag sai inteira, porque pode levar um caminho de arquivo. A variável que
        // fica no lugar para o envio e diz o que falta.
        replace_between(&text, "{%", "%}", |tag| {
            let name = tag.split_whitespace().next().unwrap_or_default();
            self.warn(format!(
                "a tag {{% {name} %}} não é importada; defina insomnia_{name} ou troque o texto"
            ));
            Some(format!("{{{{insomnia_{name}}}}}"))
        })
    }

    fn collection(mut self, document: &Value) -> Imported {
        let name = text_at(document, "name").to_owned();
        self.item.clone_from(&name);
        self.describe(&document["meta"]);
        self.leftovers(document);
        let (before, after) = self.scripts(&document["scripts"]);
        let auth = self.auth(&document["authentication"]);
        let headers = self.fields(&document["headers"]);
        let mut environments = Vec::new();
        let variables = self.environments(&document["environments"], &mut environments);
        let manifest = Manifest {
            name,
            variables,
            auth,
            before,
            after,
            ..Manifest::default()
        };
        let children = self.items(list_at(document, "collection"), "", &headers);
        Imported {
            collection: Collection {
                manifest,
                children,
                environments,
                ..Collection::default()
            },
            warnings: self.notes.0,
            source: Source::Insomnia,
        }
    }

    fn describe(&mut self, meta: &Value) {
        if !text_at(meta, "description").is_empty() {
            self.warn("a descrição não é importada");
        }
    }

    /// O que o documento guarda fora das requests e não tem lugar aqui.
    fn leftovers(&mut self, document: &Value) {
        if !list_at(&document["cookieJar"], "cookies").is_empty() {
            self.warn("os cookies guardados não são importados");
        }
        for (key, what) in [
            ("certificates", "os certificados"),
            ("testSuites", "as suítes de teste"),
        ] {
            if !list_at(document, key).is_empty() {
                self.warn(format!("{what} não são importados"));
            }
        }
        if !document["spec"]["contents"].is_null() && document["spec"]["contents"] != json!({}) {
            self.warn("a especificação OpenAPI não é importada");
        }
    }

    fn scripts(&mut self, scripts: &Value) -> (String, String) {
        let before = text_at(scripts, "preRequest").trim_end().to_owned();
        let after = text_at(scripts, "afterResponse").trim_end().to_owned();
        self.notes.scripts(&self.item, &before, &after);
        (before, after)
    }

    /// Objeto vazio é "herdar"; desligada e o que não converte são "sem auth".
    fn auth(&mut self, auth: &Value) -> Auth {
        if auth.as_object().is_none_or(Map::is_empty) {
            return Auth::Inherit;
        }
        if auth["disabled"] == json!(true) {
            return Auth::None;
        }
        match text_at(auth, "type") {
            "" => Auth::Inherit,
            "none" => Auth::None,
            "basic" => Auth::Basic {
                username: self.text(&auth["username"]),
                password: self.text(&auth["password"]),
            },
            "bearer" => {
                let token = self.text(&auth["token"]);
                match self.text(&auth["prefix"]).as_str() {
                    "" | "Bearer" => Auth::Bearer { token },
                    prefix => Auth::ApiKey {
                        name: "Authorization".to_owned(),
                        value: format!("{prefix} {token}"),
                        place: ApiKeyPlace::Header,
                    },
                }
            }
            "apikey" => Auth::ApiKey {
                name: self.text(&auth["key"]),
                value: self.text(&auth["value"]),
                place: match text_at(auth, "addTo") {
                    "" | "header" => ApiKeyPlace::Header,
                    "queryParams" => ApiKeyPlace::Query,
                    other => {
                        self.warn(format!("chave de API em \"{other}\" foi para um header"));
                        ApiKeyPlace::Header
                    }
                },
            },
            other => {
                self.warn(format!("a autenticação {other} não é importada"));
                Auth::None
            }
        }
    }

    fn fields(&mut self, list: &Value) -> Vec<Field> {
        let entries = list.as_array().into_iter().flatten();
        entries
            .map(|entry| {
                self.describe(entry);
                Field {
                    name: self.text(&entry["name"]),
                    value: self.text(&entry["value"]),
                    disabled: entry["disabled"] == json!(true),
                }
            })
            .collect()
    }

    /// `inherited` são os headers da coleção e das pastas, que aqui só existem na request.
    fn items(&mut self, items: &[Value], parent: &str, inherited: &[Field]) -> Vec<Node> {
        let mut sorted: Vec<&Value> = items.iter().collect();
        let sort_key = |item: &Value| item["meta"]["sortKey"].as_f64().unwrap_or_default();
        sorted.sort_by(|a, b| sort_key(a).total_cmp(&sort_key(b)));

        let mut nodes = Vec::new();
        for item in sorted {
            let name = text_at(item, "name").to_owned();
            self.item = label(parent, &name);
            let seq = nodes.len() as u32 + 1;
            let has = |key: &str| !item[key].is_null();
            let url = text_at(item, "url");
            if has("method") && !url.starts_with("ws:") && !url.starts_with("wss:") {
                let request = self.request(item, name, seq, inherited);
                nodes.push(Node::Request(RequestNode {
                    path: String::new(),
                    lossy: false,
                    request,
                }));
            } else if has("method") || has("url") || has("reflectionApi") {
                self.warn("não é request HTTP (gRPC, WebSocket ou outro) e não é importada");
            } else {
                let node = self.folder(item, name, seq, inherited);
                nodes.push(node);
            }
        }
        nodes
    }

    fn folder(&mut self, item: &Value, name: String, seq: u32, inherited: &[Field]) -> Node {
        self.describe(&item["meta"]);
        if item["environment"]
            .as_object()
            .is_some_and(|e| !e.is_empty())
        {
            self.warn("variáveis de pasta não são importadas");
        }
        let auth = self.auth(&item["authentication"]);
        let (before, after) = self.scripts(&item["scripts"]);
        let headers = merge(inherited, self.fields(&item["headers"]));
        let here = self.item.clone();
        let children = self.items(list_at(item, "children"), &here, &headers);
        Node::Folder(FolderNode {
            path: String::new(),
            lossy: false,
            folder: Folder {
                name,
                seq,
                auth,
                before,
                after,
            },
            children,
        })
    }

    fn request(&mut self, item: &Value, name: String, seq: u32, inherited: &[Field]) -> Request {
        self.describe(&item["meta"]);
        self.settings(&item["settings"]);
        let (before, after) = self.scripts(&item["scripts"]);
        let values: Vec<_> = list_at(item, "pathParameters")
            .iter()
            .map(|entry| (scalar(&entry["name"]), self.text(&entry["value"])))
            .collect();
        let url = self.text(&item["url"]);
        let url = fill_path(&url, &values, &self.item, &mut self.notes);
        let headers = self.fields(&item["headers"]);
        Request {
            name,
            seq,
            method: text_at(item, "method").to_uppercase(),
            url,
            query: self.fields(&item["parameters"]),
            headers: merge(inherited, headers),
            auth: self.auth(&item["authentication"]),
            body: self.body(&item["body"]),
            before,
            after,
            examples: Vec::new(),
        }
    }

    fn settings(&mut self, settings: &Value) {
        let off = json!(false);
        let changed = [
            ("encodeUrl", settings["encodeUrl"] == off),
            ("renderRequestBody", settings["renderRequestBody"] == off),
            ("cookies.send", settings["cookies"]["send"] == off),
            ("cookies.store", settings["cookies"]["store"] == off),
            (
                "followRedirects",
                !["", "global"].contains(&text_at(settings, "followRedirects")),
            ),
        ];
        for (name, is_changed) in changed {
            if is_changed {
                self.warn(format!("o ajuste \"{name}\" não é importado"));
            }
        }
    }

    fn body(&mut self, body: &Value) -> Option<Body> {
        let mime = text_at(body, "mimeType");
        match mime {
            "application/x-www-form-urlencoded" => Some(Body::Form {
                fields: self.fields(&body["params"]),
            }),
            "multipart/form-data" => Some(self.multipart(list_at(body, "params"))),
            _ if !text_at(body, "fileName").is_empty() => {
                self.warn("o corpo de arquivo não é importado; escolha o arquivo de novo");
                None
            }
            _ => {
                let text = self.text(&body["text"]);
                let content_type = match mime {
                    "application/graphql" => "application/json",
                    mime => mime,
                };
                (!text.is_empty()).then(|| Body::Raw {
                    content_type: content_type.to_owned(),
                    text,
                })
            }
        }
    }

    fn multipart(&mut self, entries: &[Value]) -> Body {
        let mut parts = Vec::new();
        for entry in entries {
            self.describe(entry);
            let name = self.text(&entry["name"]);
            if text_at(entry, "type") == "file" {
                // O caminho do arquivo não entra: é da máquina de quem exportou.
                self.warn(format!(
                    "o campo de arquivo \"{name}\" não é importado; escolha o arquivo de novo"
                ));
                continue;
            }
            parts.push(Part::Text {
                name,
                value: self.text(&entry["value"]),
                disabled: entry["disabled"] == json!(true),
            });
        }
        Body::Multipart { parts }
    }

    /// Devolve as variáveis da coleção e junta um ambiente para cada subambiente.
    /// Segredo vai sempre para `local_variables`, que fica fora do Git.
    fn environments(&mut self, base: &Value, environments: &mut Vec<Environment>) -> Variables {
        let collection = std::mem::replace(&mut self.item, text_at(base, "name").to_owned());
        let (variables, secrets) = self.values(base, &[]);
        let subs = list_at(base, "subEnvironments");
        if !secrets.is_empty() {
            let names: Vec<_> = secrets.keys().map(String::as_str).collect();
            self.warn(format!(
                "segredos do ambiente base foram para o *.local.yaml dos ambientes: {}",
                names.join(", ")
            ));
        }
        for sub in subs {
            self.item = text_at(sub, "name").to_owned();
            let (public, mut local) = self.values(sub, list_at(base, "confidentialKeys"));
            for (name, value) in &secrets {
                if !public.contains_key(name) && !local.contains_key(name) {
                    local.insert(name.clone(), value.clone());
                }
            }
            let environment = Environment {
                name: self.item.clone(),
                variables: public,
                local_variables: local,
                ..Environment::default()
            };
            add_environment(environments, environment);
        }
        // Sem subambiente, os segredos ainda precisam de um lugar fora do Git.
        if subs.is_empty() && !secrets.is_empty() {
            let environment = Environment {
                name: "base".to_owned(),
                local_variables: secrets,
                ..Environment::default()
            };
            add_environment(environments, environment);
        }
        self.item = collection;
        variables
    }

    /// As variáveis de um ambiente, separadas em públicas e segredos. Objeto vira
    /// nomes com ponto, como o Insomnia cita: `servidor.regiao`.
    fn values(&mut self, environment: &Value, also_secret: &[Value]) -> (Variables, Variables) {
        let (mut public, mut secret) = (Variables::new(), Variables::new());
        let confidential = list_at(environment, "confidentialKeys");
        // Ambiente privado não sai da máquina: tudo nele é tratado como segredo.
        let is_private = environment["meta"]["isPrivate"] == json!(true);
        let data = environment["data"].as_object().into_iter().flatten();
        for (key, value) in data {
            if key.starts_with("__insomnia") {
                self.warn("o cofre do Insomnia não é importado");
                continue;
            }
            let name = Value::String(key.clone());
            let is_secret =
                is_private || confidential.contains(&name) || also_secret.contains(&name);
            let target = if is_secret { &mut secret } else { &mut public };
            self.flatten(key, value, target);
        }
        (public, secret)
    }

    fn flatten(&mut self, name: &str, value: &Value, variables: &mut Variables) {
        match value {
            Value::Object(members) => {
                for (key, value) in members {
                    self.flatten(&format!("{name}.{key}"), value, variables);
                }
            }
            value if value == MASKED => {
                self.warn(format!("o valor de \"{name}\" não veio no arquivo"));
            }
            value => {
                variables.insert(name.to_owned(), self.text(value));
            }
        }
    }
}

/// `_.nome` e `_['nome']` viram `nome`.
fn variable_name(expression: &str) -> &str {
    if let Some(name) = expression.strip_prefix("_.") {
        return name;
    }
    let bracket = expression
        .strip_prefix("_[")
        .and_then(|rest| rest.strip_suffix(']'));
    match bracket {
        Some(quoted) => quoted.trim_matches(['\'', '"']),
        None => expression,
    }
}

/// O header de mais perto da request ganha do herdado com o mesmo nome.
fn merge(inherited: &[Field], own: Vec<Field>) -> Vec<Field> {
    let is_replaced = |header: &Field| {
        own.iter()
            .any(|mine| !mine.disabled && mine.name.eq_ignore_ascii_case(&header.name))
    };
    let kept = inherited.iter().filter(|header| !is_replaced(header));
    let mut headers: Vec<_> = kept.cloned().collect();
    headers.extend(own);
    headers
}
