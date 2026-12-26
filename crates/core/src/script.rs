//! Roda um script no QuickJS, isolado do computador: entra JSON, sai JSON.

use std::cell::Cell;
use std::rc::Rc;
use std::sync::LazyLock;
use std::time::{Duration, Instant};

use indexmap::IndexMap;
use rquickjs::context::EvalOptions;
use rquickjs::promise::PromiseHookType;
use rquickjs::{CatchResultExt, CaughtError, Context, Ctx, Function, Persistent, Runtime};
use serde::{Deserialize, Serialize};

use crate::model::{Environment, Field, HttpResponse, ResolvedRequest, TestResult, Variables};

/// O que existe em `rq`, `pm` e `insomnia`. O importador avisa sobre o resto.
pub const SUPPORTED_API: &[&str] = &[
    "test",
    "expect",
    "request.method",
    "request.url",
    "request.body",
    "request.headers.get",
    "request.headers.set",
    "request.headers.add",
    "request.headers.upsert",
    "request.headers.remove",
    "response.status",
    "response.code",
    "response.statusText",
    "response.headers.get",
    "response.text",
    "response.json",
    "response.responseTime",
    "response.size",
    "response.to.have.status",
    "response.to.have.header",
    "response.to.be.ok",
    "variables.get",
    "variables.set",
    "collectionVariables.get",
    "collectionVariables.set",
    "environment.get",
    "environment.set",
    "environment.unset",
    "info.requestName",
];

const PRELUDE: &str = include_str!("script_prelude.js");
/// O nome que aparece na pilha de erros do script da pessoa. O rquickjs chama de
/// `eval_script` o que roda sem nome, como o prelúdio: este não pode ser o fim daquele.
const FILE_NAME: &str = "script.js";
/// Para colher o resultado depois que o tempo ou a memória do script acabou.
const FINISH_TIME: Duration = Duration::from_secs(1);
const FINISH_MEMORY: usize = 16 * 1024 * 1024;

/// O chai como função, no lugar de módulo: assim nada dele fica no escopo global.
static CHAI: LazyLock<String> = LazyLock::new(|| {
    let source = include_str!("../vendor/chai.js");
    let source = source.rsplit_once("\nexport {").map_or(source, |(s, _)| s);
    format!(
        "(function (EventTarget, Event) {{ 'use strict';\n{source}\nreturn {{ expect, config }}; }})"
    )
});

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScriptLimits {
    pub time_ms: u64,
    pub memory_bytes: usize,
    pub stack_bytes: usize,
}

impl Default for ScriptLimits {
    fn default() -> Self {
        Self {
            time_ms: 5000,
            memory_bytes: 32 * 1024 * 1024,
            stack_bytes: 512 * 1024,
        }
    }
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct ScriptInput {
    pub request_name: String,
    /// Antes do envio, com `{{variavel}}`; depois, como saiu.
    pub request: ResolvedRequest,
    /// `None` no script "antes".
    pub response: Option<ScriptResponse>,
    pub collection: Variables,
    pub environment: Environment,
    pub runtime: Variables,
    pub overrides: Variables,
}

#[derive(Debug, Clone, Serialize)]
pub struct ScriptResponse {
    status: u16,
    status_text: String,
    headers: Vec<Field>,
    truncated: bool,
    elapsed_ms: u64,
    size_bytes: u64,
    /// Vai fora do JSON para não ocupar o dobro da memória do script.
    #[serde(skip)]
    body: String,
}

impl From<&HttpResponse> for ScriptResponse {
    fn from(response: &HttpResponse) -> Self {
        Self {
            status: response.status,
            status_text: response.status_text.clone(),
            headers: response.headers.clone(),
            truncated: response.truncated,
            elapsed_ms: response.elapsed_ms,
            size_bytes: response.size_bytes,
            body: String::from_utf8_lossy(&response.body).into_owned(),
        }
    }
}

/// O que o script fez. Com `error`, é o que ele fez até parar.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ScriptOutput {
    pub request: ResolvedRequest,
    /// Todas as variáveis de execução, não só as que mudaram.
    pub runtime: Variables,
    /// O que mudou no ambiente. `None` para a variável apagada.
    pub environment: IndexMap<String, Option<String>>,
    /// Todo valor posto em variável, mesmo o que foi trocado depois.
    pub defined: Vec<String>,
    pub tests: Vec<TestResult>,
    pub logs: Vec<String>,
    #[serde(skip)]
    pub error: Option<ScriptError>,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ScriptError {
    #[error("interrompido depois de {0} ms")]
    Timeout(u64),
    #[error("passou do limite de {} MB de memória", .0 / 1024 / 1024)]
    Memory(usize),
    #[error("código assíncrono não é suportado")]
    Async,
    #[error("{0}")]
    Thrown(String),
    #[error("request.body precisa ser texto ou um corpo como o do arquivo YAML: {0}")]
    InvalidOutput(String),
    #[error("o motor de scripts falhou: {0}")]
    Engine(String),
}

/// Roda o script num motor novo, que acaba junto com ele.
///
/// Bloqueia a thread. O tempo é conferido entre instruções: uma função do motor
/// que percorre `new Array(2 ** 32 - 1)` não para, e quem chama precisa desistir
/// dela por fora, como faz `execute`.
pub fn run_script(source: &str, input: &ScriptInput, limits: ScriptLimits) -> ScriptOutput {
    Sandbox::new(limits)
        .and_then(|sandbox| sandbox.run(source, input))
        .unwrap_or_else(|error| ScriptOutput {
            error: Some(error),
            ..ScriptOutput::default()
        })
}

struct Sandbox {
    limits: ScriptLimits,
    context: Context,
    runtime: Runtime,
    deadline: Rc<Cell<Instant>>,
    was_interrupted: Rc<Cell<bool>>,
    made_promise: Rc<Cell<bool>>,
}

impl Sandbox {
    fn new(limits: ScriptLimits) -> Result<Self, ScriptError> {
        let engine = |error: rquickjs::Error| ScriptError::Engine(error.to_string());
        let runtime = Runtime::new().map_err(engine)?;
        runtime.set_memory_limit(limits.memory_bytes);
        runtime.set_max_stack_size(limits.stack_bytes);
        let deadline = Rc::new(Cell::new(
            Instant::now() + Duration::from_millis(limits.time_ms),
        ));
        let was_interrupted = Rc::new(Cell::new(false));
        let made_promise = Rc::new(Cell::new(false));
        runtime.set_interrupt_handler(Some(Box::new({
            let (deadline, was_interrupted) = (deadline.clone(), was_interrupted.clone());
            move || {
                let is_over = Instant::now() > deadline.get();
                was_interrupted.set(was_interrupted.get() || is_over);
                is_over
            }
        })));
        // Uma Promise que ninguém resolve não deixa tarefa pendente nem rejeição:
        // só o nascimento dela conta que o script esperava rodar algo depois.
        runtime.set_promise_hook(Some(Box::new({
            let made_promise = made_promise.clone();
            move |_, kind, _, _| {
                if kind == PromiseHookType::Init {
                    made_promise.set(true);
                }
            }
        })));
        let context = Context::full(&runtime).map_err(engine)?;
        Ok(Self {
            limits,
            context,
            runtime,
            deadline,
            was_interrupted,
            made_promise,
        })
    }

    fn run(&self, source: &str, input: &ScriptInput) -> Result<ScriptOutput, ScriptError> {
        let finish = self.context.with(|ctx| {
            let finish = prepare(&ctx, input).catch(&ctx);
            finish
                .map(|finish| Persistent::save(&ctx, finish))
                .map_err(|error| self.error_from(&error))
        })?;
        let error = self.context.with(|ctx| {
            let mut options = EvalOptions::default();
            // Script do Postman usa variável sem declarar.
            options.strict = false;
            options.filename = Some(FILE_NAME.to_owned());
            let result = ctx.eval_with_options::<rquickjs::Value, _>(source, options);
            result.catch(&ctx).err().map(|e| self.error_from(&e))
        });
        let is_async = self.made_promise.get() || self.runtime.is_job_pending();
        let error = error.or(is_async.then_some(ScriptError::Async));

        self.runtime
            .set_memory_limit(self.limits.memory_bytes + FINISH_MEMORY);
        self.deadline.set(Instant::now() + FINISH_TIME);
        let output = self.context.with(|ctx| {
            let finish = finish.restore(&ctx).catch(&ctx);
            let json = finish.and_then(|finish| finish.call::<_, String>(()).catch(&ctx));
            json.map_err(|error| self.error_from(&error))
        });
        let output = output.and_then(|json| {
            serde_json::from_str::<ScriptOutput>(&json)
                .map_err(|error| ScriptError::InvalidOutput(error.to_string()))
        });
        match (output, error) {
            (Ok(output), error) => Ok(ScriptOutput { error, ..output }),
            // O primeiro erro explica o segundo.
            (Err(_), Some(error)) | (Err(error), None) => Err(error),
        }
    }

    fn error_from(&self, error: &CaughtError<'_>) -> ScriptError {
        if self.was_interrupted.get() {
            return ScriptError::Timeout(self.limits.time_ms);
        }
        let exception = match error {
            CaughtError::Error(error) => return ScriptError::Engine(error.to_string()),
            // Sem memória nem para criar o erro, o QuickJS lança `null`.
            CaughtError::Value(value) if value.is_null() => {
                return ScriptError::Memory(self.limits.memory_bytes);
            }
            CaughtError::Value(value) => {
                let text = value.get::<rquickjs::Coerced<String>>();
                let text = text.map_or_else(|_| "erro sem mensagem".to_owned(), |text| text.0);
                return ScriptError::Thrown(text);
            }
            CaughtError::Exception(exception) => exception,
        };
        let message = exception.message().unwrap_or_default();
        if message == "out of memory" {
            return ScriptError::Memory(self.limits.memory_bytes);
        }
        let name = exception.get::<_, rquickjs::Coerced<String>>("name");
        let name = name.map_or_else(|_| "Error".to_owned(), |name| name.0);
        let line = exception.stack().and_then(|stack| line_of(&stack));
        ScriptError::Thrown(match line {
            Some(line) => format!("{name}: {message} (linha {line})"),
            None => format!("{name}: {message}"),
        })
    }
}

fn prepare<'js>(ctx: &Ctx<'js>, input: &ScriptInput) -> rquickjs::Result<Function<'js>> {
    let json = serde_json::to_string(input).map_err(|_| rquickjs::Error::Unknown)?;
    let body = input.response.as_ref().map(|response| &*response.body);
    let chai: Function = ctx.eval(CHAI.as_str())?;
    let prelude: Function = ctx.eval(PRELUDE)?;
    prelude.call((chai, ctx.json_parse(json)?, body))
}

/// A linha do script da pessoa mais perto do erro, em `at f (script.js:3:5)`.
fn line_of(stack: &str) -> Option<u32> {
    stack.lines().find_map(|frame| {
        let (_, place) = frame.rsplit_once(&format!("{FILE_NAME}:"))?;
        place.split(':').next()?.trim_end_matches(')').parse().ok()
    })
}
