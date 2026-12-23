use std::io::{self, Write};
use std::ops::ControlFlow;
use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Args, ValueEnum};
use requisita_core::execute::{Session, run_collection};
use requisita_core::http::build_client;
use requisita_core::store::load_collection;

use crate::report::{Mask, RequestReport, RunReport, summary_text, warn_unprotected_secrets};
use crate::vars::VarArgs;

/// Nada foi enviado. É também a saída do clap para argumento errado.
const REFUSED: u8 = 2;

#[derive(Args)]
pub struct RunArgs {
    /// Pasta da coleção, a que tem requisita.yaml
    collection: PathBuf,
    /// Roda só esta pasta da coleção, por exemplo usuarios/admin
    #[arg(long)]
    folder: Option<String>,
    /// Para na primeira request com falha
    #[arg(long)]
    bail: bool,
    /// Formato do relatório
    #[arg(long, value_enum, default_value_t = Reporter::Text)]
    reporter: Reporter,
    /// Envia arquivo de multipart que está fora da pasta da coleção
    #[arg(long)]
    allow_external_files: bool,
    #[command(flatten)]
    vars: VarArgs,
}

#[derive(Clone, Copy, PartialEq, Eq, ValueEnum)]
enum Reporter {
    Text,
    Json,
}

/// Saída 0 se tudo passou, 1 se algo falhou e 2 se nada foi enviado.
pub async fn run(args: RunArgs) -> ExitCode {
    match run_and_report(args).await {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(Stop::Refused(reasons)) => {
            eprintln!("nada foi enviado:");
            for reason in reasons {
                eprintln!("  {reason}");
            }
            ExitCode::from(REFUSED)
        }
        Err(Stop::Output(error)) => {
            eprintln!("erro: não consegui escrever o relatório: {error}");
            ExitCode::FAILURE
        }
    }
}

enum Stop {
    Refused(Vec<String>),
    Output(io::Error),
}

impl From<io::Error> for Stop {
    fn from(error: io::Error) -> Self {
        Self::Output(error)
    }
}

/// `true` se todas passaram.
async fn run_and_report(args: RunArgs) -> Result<bool, Stop> {
    let refused = |error: String| Stop::Refused(vec![error]);
    let collection = load_collection(&args.collection).map_err(|e| refused(e.to_string()))?;
    warn_unprotected_secrets(&collection);
    let client = build_client(&collection.manifest.settings).map_err(|e| refused(e.to_string()))?;
    let mut session = Session::new(client);
    session.overrides = args.vars.overrides();
    session.environment = args.vars.env;
    session.allow_any_file = args.allow_external_files;
    let folder = args
        .folder
        .as_deref()
        .map(|path| path.trim_end_matches('/'));

    let mut mask = Mask::default();
    mask.add(session.secrets(&collection));
    let mut reports = Vec::new();
    let mut written = Ok(());
    let result = run_collection(&collection, folder, &mut session, |execution, session| {
        mask.add(session.secrets(&collection));
        mask.add_credentials(execution);
        let report = RequestReport::new(execution);
        match args.reporter {
            Reporter::Json => reports.push(report),
            Reporter::Text => {
                written = writeln!(io::stdout(), "{}", report.masked(&mask).to_text());
            }
        }
        if written.is_err() || (args.bail && !execution.passed()) {
            return ControlFlow::Break(());
        }
        ControlFlow::Continue(())
    })
    .await;
    written?;
    let summary = result.map_err(|error| {
        let reasons = error.reasons.iter();
        Stop::Refused(reasons.map(|reason| mask.text(reason)).collect())
    })?;

    let all_passed = summary.failed == 0;
    let mut output = io::stdout();
    match args.reporter {
        Reporter::Text => write!(output, "{}", summary_text(&summary))?,
        Reporter::Json => {
            // A máscara de agora conhece também os segredos que surgiram depois.
            let reports = reports.into_iter().map(|report| report.masked(&mask));
            let report = RunReport {
                collection: &collection.manifest.name,
                requests: reports.collect(),
                summary,
            };
            serde_json::to_writer_pretty(&mut output, &report).map_err(io::Error::from)?;
            writeln!(output)?;
        }
    }
    Ok(all_passed)
}
