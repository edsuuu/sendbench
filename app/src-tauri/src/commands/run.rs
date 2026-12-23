//! Rodar a coleção ou uma pasta.

use std::ops::ControlFlow;
use std::path::PathBuf;

use sendbench_core::execute::{self, RunRefused, RunSummary};
use sendbench_core::model::{Execution, TestResult};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Runtime, State};

use crate::workspace::{CANCELLED, Workspace};

pub const RUN_PROGRESS: &str = "run-progress";

/// Uma request que terminou. Sem headers e sem corpos: 500 respostas de 5 MB não
/// cabem na tela.
#[derive(Debug, Clone, Serialize)]
pub struct RunProgress {
    pub collection_id: usize,
    pub path: String,
    pub name: String,
    pub passed: bool,
    pub status: Option<u16>,
    pub elapsed_ms: Option<u64>,
    pub tests: Vec<TestResult>,
    pub logs: Vec<String>,
    pub error: Option<String>,
    /// Só `send_request` pede confirmação e envia este arquivo.
    pub external_file: Option<PathBuf>,
}

impl RunProgress {
    pub fn new(collection_id: usize, execution: &Execution) -> Self {
        let response = execution.response.as_ref();
        Self {
            collection_id,
            path: execution.path.clone(),
            name: execution.name.clone(),
            passed: execution.passed(),
            status: response.map(|response| response.status),
            elapsed_ms: response.map(|response| response.elapsed_ms),
            tests: execution.tests.clone(),
            logs: execution.logs.clone(),
            error: execution.error.clone(),
            external_file: execution.external_file.clone(),
        }
    }
}

/// Em JSON: `{"refused": ["..."]}` ou `{"failed": "..."}`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum RunError {
    /// Nada foi enviado, e por quê.
    Refused(Vec<String>),
    /// Cancelada no meio ou coleção que não abre.
    Failed(String),
}

impl From<RunRefused> for RunError {
    fn from(refused: RunRefused) -> Self {
        Self::Refused(refused.reasons)
    }
}

impl From<String> for RunError {
    fn from(message: String) -> Self {
        Self::Failed(message)
    }
}

/// Manda [`RUN_PROGRESS`] a cada request. Divide a vez com `send_request`: um
/// envio aborta a execução, a execução aborta um envio, e `cancel_request` para
/// os dois.
#[tauri::command(rename_all = "snake_case")]
pub async fn run_collection<R: Runtime>(
    app: AppHandle<R>,
    workspace: State<'_, Workspace>,
    collection_id: usize,
    folder: Option<String>,
    environment: Option<String>,
) -> Result<RunSummary, RunError> {
    let open = workspace.get(collection_id)?;
    let (_, cancelled) = open.start_send();
    let running = async {
        let (collection, mut session) = open.load().await?;
        session.environment = environment;
        session.allowed_files = Vec::new();
        // Ninguém salva resposta de execução, e os arquivos ficariam sobrando.
        session.spool_dir = None;
        let report = |execution: &Execution, _: &_| {
            let progress = RunProgress::new(collection_id, execution);
            if let Err(error) = app.emit(RUN_PROGRESS, progress) {
                eprintln!("[ERRO] a tela não recebeu {RUN_PROGRESS}: {error}");
            }
            ControlFlow::Continue(())
        };
        let folder = folder.as_deref();
        Ok(execute::run_collection(&collection, folder, &mut session, report).await?)
    };
    tokio::select! {
        summary = running => summary,
        _ = cancelled => Err(RunError::Failed(CANCELLED.to_owned())),
    }
}
