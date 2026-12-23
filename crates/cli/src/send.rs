use std::error::Error;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::Args;
use sendbench_core::execute::{Session, execute_request};
use sendbench_core::http::build_client;
use sendbench_core::model::HttpResponse;
use sendbench_core::store::{MANIFEST_FILE, load_collection};

use crate::report::{Mask, RequestReport, warn_unprotected_secrets};
use crate::vars::VarArgs;

#[derive(Args)]
pub struct SendArgs {
    /// Arquivo da request dentro de uma coleção
    file: PathBuf,
    /// Envia arquivo de multipart que está fora da pasta da coleção
    #[arg(long)]
    allow_external_files: bool,
    /// Mostra o valor de Set-Cookie
    #[arg(long)]
    show_secrets: bool,
    #[command(flatten)]
    vars: VarArgs,
}

pub async fn run(args: SendArgs) -> ExitCode {
    match send(args).await {
        Ok(code) => code,
        Err(error) => {
            eprintln!("erro: {error}");
            ExitCode::FAILURE
        }
    }
}

/// Falha antes do envio é `Err`; do envio em diante, vai no relatório.
async fn send(args: SendArgs) -> Result<ExitCode, Box<dyn Error>> {
    let (root, rel_path) = locate(&args.file)?;
    let collection = load_collection(&root)?;
    warn_unprotected_secrets(&collection);
    let broken = collection.problems.iter().find(|p| p.path == rel_path);
    if let Some(problem) = broken {
        return Err(format!("{}: {}", problem.path, problem.message).into());
    }
    let mut session = Session::new(build_client(&collection.manifest.settings)?);
    session.overrides = args.vars.overrides();
    session.environment = args.vars.env;
    session.allow_any_file = args.allow_external_files;

    let execution = execute_request(&collection, &rel_path, &mut session).await;
    if let Some(response) = &execution.response {
        print_response(response, args.show_secrets)?;
    }
    let mut mask = Mask::default();
    mask.add(session.secrets(&collection));
    mask.add_credentials(&execution);
    // Na saída de erro, para a saída padrão ter só a resposta.
    eprint!("{}", RequestReport::new(&execution).masked(&mask).details());
    if execution.passed() {
        Ok(ExitCode::SUCCESS)
    } else {
        Ok(ExitCode::FAILURE)
    }
}

/// Sobe do arquivo até a pasta com `sendbench.yaml`.
fn locate(file: &Path) -> Result<(PathBuf, String), Box<dyn Error>> {
    let file = file
        .canonicalize()
        .map_err(|error| format!("{}: {error}", file.display()))?;
    let root = file
        .ancestors()
        .skip(1)
        .find(|folder| folder.join(MANIFEST_FILE).is_file())
        .ok_or_else(|| {
            format!(
                "{} não está numa coleção: falta {MANIFEST_FILE}",
                file.display()
            )
        })?;
    let parts: Vec<_> = file
        .strip_prefix(root)?
        .iter()
        .map(|part| part.to_string_lossy())
        .collect();
    Ok((root.to_owned(), parts.join("/")))
}

fn print_response(response: &HttpResponse, show_secrets: bool) -> io::Result<()> {
    let mut output = io::stdout().lock();
    writeln!(
        output,
        "{} {}  {} ms  {} bytes\n",
        response.status, response.status_text, response.elapsed_ms, response.size_bytes
    )?;
    for header in &response.headers {
        let is_secret = !show_secrets && header.name.eq_ignore_ascii_case("set-cookie");
        let value = if is_secret { "***" } else { &header.value };
        writeln!(output, "{}: {value}", header.name)?;
    }
    writeln!(output)?;
    output.write_all(&response.body)?;
    writeln!(output)?;
    if response.truncated {
        eprintln!(
            "aviso: mostrando os primeiros {} bytes do corpo",
            response.body.len()
        );
    }
    Ok(())
}
