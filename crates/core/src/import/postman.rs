//! Coleção v2.1 e ambiente do Postman.

use percent_encoding::percent_decode_str;
use serde_json::{Value, json};

use super::{
    ImportError, Imported, Notes, Source, add_environment, fill_path, label, list_at,
    replace_between, scalar, text_at,
};
use crate::model::{
    ApiKeyPlace, Auth, Body, Collection, Environment, Example, Field, Folder, FolderNode, Manifest,
    Node, Part, Request, RequestNode, Variables,
};

/// Dinâmicas que o sendbench tem com o mesmo nome.
const DYNAMIC: &[&str] = &["$uuid", "$timestamp", "$isoTimestamp", "$randomInt"];

pub(super) fn convert(document: &Value) -> Result<Imported, ImportError> {
    let schema = text_at(&document["info"], "schema");
    if schema.contains("/v2.1") {
        return Ok(Converter::default().collection(document));
    }
    if schema.contains("/v2.0") {
        return Err(ImportError::Version("v2.0"));
    }
    if document["_postman_variable_scope"].is_string() && document["values"].is_array() {
        return Ok(Converter::default().environment(document));
    }
    Err(ImportError::Unknown(String::new()))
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

    /// Texto que o envio vai interpolar.
    fn text(&mut self, value: &Value) -> String {
        replace_between(&scalar(value), "{{", "}}", |name| match name {
            "$guid" | "$randomUUID" => Some("{{$uuid}}".to_owned()),
            name if name.starts_with('$') && !DYNAMIC.contains(&name) => {
                self.warn(format!("a variável dinâmica {{{{{name}}}}} não existe"));
                None
            }
            _ => None,
        })
    }

    fn collection(mut self, document: &Value) -> Imported {
        let info = &document["info"];
        let name = text_at(info, "name").to_owned();
        self.item.clone_from(&name);
        self.describe(info);
        self.unsupported(document);
        let (before, after) = self.events(document);
        let manifest = Manifest {
            name,
            variables: self.variables(&document["variable"]),
            auth: self.auth(&document["auth"]),
            before,
            after,
            ..Manifest::default()
        };
        let children = self.items(list_at(document, "item"), "");
        Imported {
            collection: Collection {
                manifest,
                children,
                ..Collection::default()
            },
            warnings: self.notes.0,
            source: Source::Postman,
        }
    }

    fn environment(mut self, document: &Value) -> Imported {
        let name = text_at(document, "name").to_owned();
        self.item.clone_from(&name);
        let mut environment = Environment {
            name,
            ..Environment::default()
        };
        for entry in list_at(document, "values") {
            let key = text_at(entry, "key");
            if entry["enabled"] == json!(false) {
                self.warn(format!("a variável desligada \"{key}\" não foi importada"));
                continue;
            }
            let values = if text_at(entry, "type") == "secret" {
                &mut environment.local_variables
            } else {
                &mut environment.variables
            };
            values.insert(key.to_owned(), self.text(&entry["value"]));
        }
        let mut collection = Collection::default();
        collection.manifest.name.clone_from(&environment.name);
        add_environment(&mut collection.environments, environment);
        Imported {
            collection,
            warnings: self.notes.0,
            source: Source::PostmanEnvironment,
        }
    }

    fn describe(&mut self, value: &Value) {
        if !value["description"].is_null() && value["description"] != json!("") {
            self.warn("a descrição não é importada");
        }
    }

    fn unsupported(&mut self, value: &Value) {
        for key in ["protocolProfileBehavior", "proxy", "certificate"] {
            if value[key].as_object().is_some_and(|set| !set.is_empty()) {
                self.warn(format!("o ajuste \"{key}\" não é importado"));
            }
        }
    }

    fn variables(&mut self, list: &Value) -> Variables {
        let mut variables = Variables::new();
        for entry in list.as_array().into_iter().flatten() {
            let key = text_at(entry, "key");
            if entry["disabled"] == json!(true) {
                self.warn(format!("a variável desligada \"{key}\" não foi importada"));
                continue;
            }
            variables.insert(key.to_owned(), self.text(&entry["value"]));
        }
        variables
    }

    /// Os scripts "antes" e "depois" de uma coleção, pasta ou request.
    fn events(&mut self, value: &Value) -> (String, String) {
        let (mut before, mut after) = (Vec::new(), Vec::new());
        for event in list_at(value, "event") {
            let listen = text_at(event, "listen");
            let script = &event["script"];
            let source = match &script["exec"] {
                Value::Array(lines) => lines.iter().map(scalar).collect::<Vec<_>>().join("\n"),
                other => scalar(other),
            };
            // O Postman exporta `"packages": {}` em script que não usa pacote nenhum.
            let has_packages = script["packages"]
                .as_object()
                .is_some_and(|set| !set.is_empty());
            if has_packages || !scalar(&script["src"]).is_empty() {
                self.warn("script de arquivo ou pacote externo não é importado");
            }
            if source.trim().is_empty() {
                continue;
            }
            if event["disabled"] == json!(true) {
                self.warn(format!("o script desligado \"{listen}\" não foi importado"));
                continue;
            }
            match listen {
                "prerequest" => before.push(source),
                "test" => after.push(source),
                _ => self.warn(format!("o evento \"{listen}\" não é importado")),
            }
        }
        let (before, after) = (before.join("\n"), after.join("\n"));
        self.notes.scripts(&self.item, &before, &after);
        (before, after)
    }

    /// `noauth` e o que não converte viram "sem auth": herdar mandaria a credencial
    /// de cima no lugar.
    fn auth(&mut self, auth: &Value) -> Auth {
        if auth.is_null() {
            return Auth::Inherit;
        }
        let kind = text_at(auth, "type");
        // Lista de `{key, value}` na v2.1; objeto em exports antigos.
        let parameters = &auth[kind];
        let mut parameter = |name: &str| {
            let entry = parameters
                .as_array()
                .and_then(|list| list.iter().find(|entry| entry["key"] == name));
            self.text(entry.map_or(&parameters[name], |entry| &entry["value"]))
        };
        match kind {
            "noauth" => Auth::None,
            "basic" => Auth::Basic {
                username: parameter("username"),
                password: parameter("password"),
            },
            "bearer" => Auth::Bearer {
                token: parameter("token"),
            },
            "apikey" => Auth::ApiKey {
                name: parameter("key"),
                value: parameter("value"),
                place: if parameter("in") == "query" {
                    ApiKeyPlace::Query
                } else {
                    ApiKeyPlace::Header
                },
            },
            other => {
                self.warn(format!("a autenticação {other} não é importada"));
                Auth::None
            }
        }
    }

    fn items(&mut self, items: &[Value], parent: &str) -> Vec<Node> {
        let mut nodes = Vec::new();
        for item in items {
            let name = text_at(item, "name").to_owned();
            self.item = label(parent, &name);
            let seq = nodes.len() as u32 + 1;
            if item["item"].is_array() {
                let node = self.folder(item, name, seq);
                nodes.push(node);
            } else if item["request"].is_null() {
                self.warn("item sem request não é importado");
            } else {
                let request = self.request(item, name, seq);
                nodes.push(Node::Request(RequestNode {
                    path: String::new(),
                    lossy: false,
                    request,
                }));
            }
        }
        nodes
    }

    fn folder(&mut self, item: &Value, name: String, seq: u32) -> Node {
        self.describe(item);
        self.unsupported(item);
        if !list_at(item, "variable").is_empty() {
            self.warn("variáveis de pasta não são importadas");
        }
        let auth = self.auth(&item["auth"]);
        let (before, after) = self.events(item);
        let here = self.item.clone();
        let children = self.items(list_at(item, "item"), &here);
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

    fn request(&mut self, item: &Value, name: String, seq: u32) -> Request {
        // Um texto no lugar do objeto é um GET nesse endereço.
        let shorthand;
        let request = match &item["request"] {
            Value::String(url) => {
                shorthand = json!({ "url": url });
                &shorthand
            }
            request => request,
        };
        self.describe(item);
        self.describe(request);
        self.unsupported(item);
        self.unsupported(request);
        if !list_at(item, "variable").is_empty() {
            self.warn("variáveis de request não são importadas");
        }
        let (before, after) = self.events(item);
        let (url, query) = self.url(&request["url"]);
        let method = text_at(request, "method").to_uppercase();
        Request {
            name,
            seq,
            method: if method.is_empty() {
                "GET".to_owned()
            } else {
                method
            },
            url,
            query,
            headers: self.headers(&request["header"]),
            auth: self.auth(&request["auth"]),
            body: self.body(&request["body"]),
            before,
            after,
            examples: self.examples(list_at(item, "response")),
        }
    }

    /// A URL sem a query e a query em campos, para os desligados não se perderem.
    fn url(&mut self, url: &Value) -> (String, Vec<Field>) {
        if !url.is_object() {
            return (self.text(url), Vec::new());
        }
        let mut address = match text_at(url, "raw") {
            "" => join_url(url),
            raw => raw.to_owned(),
        };
        let mut query = Vec::new();
        let entries = list_at(url, "query");
        if !entries.is_empty() {
            address.truncate(address.find('?').unwrap_or(address.len()));
            for entry in entries {
                self.describe(entry);
                query.push(Field {
                    name: decode(&self.text(&entry["key"])),
                    value: decode(&self.text(&entry["value"])),
                    disabled: entry["disabled"] == json!(true),
                });
            }
        }
        let values: Vec<_> = list_at(url, "variable")
            .iter()
            .map(|entry| (scalar(&entry["key"]), self.text(&entry["value"])))
            .collect();
        let address = self.text(&Value::String(address));
        let address = fill_path(&address, &values, &self.item, &mut self.notes);
        (address, query)
    }

    fn fields(&mut self, list: &Value) -> Vec<Field> {
        let entries = list.as_array().into_iter().flatten();
        entries
            .map(|entry| {
                self.describe(entry);
                Field {
                    name: self.text(&entry["key"]),
                    value: self.text(&entry["value"]),
                    disabled: entry["disabled"] == json!(true),
                }
            })
            .collect()
    }

    fn headers(&mut self, header: &Value) -> Vec<Field> {
        if header.as_str().is_some_and(|text| !text.is_empty()) {
            self.warn("headers escritos como texto único não são importados");
        }
        self.fields(header)
    }

    fn body(&mut self, body: &Value) -> Option<Body> {
        if body.is_null() {
            return None;
        }
        if body["disabled"] == json!(true) {
            self.warn("o corpo desligado não foi importado");
            return None;
        }
        match text_at(body, "mode") {
            "" => None,
            "raw" => {
                let content_type = match text_at(&body["options"]["raw"], "language") {
                    "json" => "application/json",
                    "xml" => "application/xml",
                    "html" => "text/html",
                    "javascript" => "application/javascript",
                    "text" => "text/plain",
                    _ => "",
                };
                let text = self.text(&body["raw"]);
                (!text.is_empty()).then(|| Body::Raw {
                    content_type: content_type.to_owned(),
                    text,
                })
            }
            "urlencoded" => Some(Body::Form {
                fields: self.fields(&body["urlencoded"]),
            }),
            "formdata" => Some(self.multipart(list_at(body, "formdata"))),
            "graphql" => Some(self.graphql(&body["graphql"])),
            "file" => {
                self.warn("o corpo de arquivo não é importado; escolha o arquivo de novo");
                None
            }
            other => {
                self.warn(format!("o corpo \"{other}\" não é importado"));
                None
            }
        }
    }

    fn multipart(&mut self, entries: &[Value]) -> Body {
        let mut parts = Vec::new();
        for entry in entries {
            self.describe(entry);
            let name = self.text(&entry["key"]);
            if text_at(entry, "type") == "file" {
                // O caminho do arquivo não entra: é da máquina de quem exportou.
                self.warn(format!(
                    "o campo de arquivo \"{name}\" não é importado; escolha o arquivo de novo"
                ));
                continue;
            }
            if !text_at(entry, "contentType").is_empty() {
                self.warn(format!("o tipo do campo \"{name}\" não é importado"));
            }
            parts.push(Part::Text {
                name,
                value: self.text(&entry["value"]),
                disabled: entry["disabled"] == json!(true),
            });
        }
        Body::Multipart { parts }
    }

    /// GraphQL é um POST de JSON. As variáveis ficam como texto porque podem ter
    /// `{{variavel}}` fora de aspas.
    fn graphql(&mut self, graphql: &Value) -> Body {
        let query = Value::String(self.text(&graphql["query"])).to_string();
        let variables = self.text(&graphql["variables"]);
        let variables = match variables.trim() {
            "" => "{}",
            variables => variables,
        };
        Body::Raw {
            content_type: "application/json".to_owned(),
            text: format!("{{\n  \"query\": {query},\n  \"variables\": {variables}\n}}"),
        }
    }

    fn examples(&mut self, responses: &[Value]) -> Vec<Example> {
        responses
            .iter()
            .map(|response| {
                let name = text_at(response, "name").to_owned();
                let code = response["code"].as_u64();
                let status = code.filter(|code| (200..=599).contains(code));
                if status.is_none() {
                    self.warn(format!(
                        "o exemplo \"{name}\" não tinha um status válido; ficou 200"
                    ));
                }
                let headers = list_at(response, "header")
                    .iter()
                    .map(|header| Field::new(scalar(&header["key"]), scalar(&header["value"])))
                    .collect();
                Example {
                    name,
                    status: status.unwrap_or(200) as u16,
                    headers,
                    body: scalar(&response["body"]),
                }
            })
            .collect()
    }
}

/// Export sem `raw`: monta a URL com os pedaços.
fn join_url(url: &Value) -> String {
    let joined = |value: &Value, separator: &str| match value {
        Value::Array(parts) => parts.iter().map(scalar).collect::<Vec<_>>().join(separator),
        other => scalar(other),
    };
    let mut address = joined(&url["host"], ".");
    if let Some(protocol) = url["protocol"].as_str() {
        address = format!("{protocol}://{address}");
    }
    if !url["port"].is_null() {
        address = format!("{address}:{}", scalar(&url["port"]));
    }
    let path = joined(&url["path"], "/");
    if !path.is_empty() {
        address = format!("{address}/{}", path.trim_start_matches('/'));
    }
    address
}

/// O Postman guarda a query já codificada; o envio codifica de novo.
fn decode(text: &str) -> String {
    percent_decode_str(text).decode_utf8_lossy().into_owned()
}
