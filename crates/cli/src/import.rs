use std::error::Error;
use std::io::{self, Write};
use std::path::PathBuf;
use std::process::ExitCode;

use clap::Args;
use sendbench_core::import::{Report, Source, import_files};
use sendbench_core::store::write_collection;

use crate::report::Mask;

#[derive(Args)]
pub struct ImportArgs {
    /// Coleção do Postman v2.1 ou do Insomnia v5, e ambientes do Postman
    #[arg(required = true)]
    files: Vec<PathBuf>,
    /// Pasta nova ou vazia onde a coleção é criada
    #[arg(long)]
    out: PathBuf,
}

/// Saída 2 quando nada foi importado.
pub fn run(args: ImportArgs) -> ExitCode {
    match import(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("erro: {error}");
            ExitCode::from(2)
        }
    }
}

fn import(args: &ImportArgs) -> Result<(), Box<dyn Error>> {
    let imported = import_files(&args.files)?;
    write_collection(&args.out, &imported.collection)?;
    print(&imported.report(), args)?;
    Ok(())
}

fn print(report: &Report, args: &ImportArgs) -> io::Result<()> {
    // Os nomes vêm do arquivo e não podem comandar o terminal.
    let safe = |text: &str| Mask::default().text(text);
    let from = match report.source {
        Source::Postman => "Postman",
        Source::PostmanEnvironment => "ambiente do Postman",
        Source::Insomnia => "Insomnia",
    };
    let mut output = io::stdout().lock();
    writeln!(
        output,
        "{from}: \"{}\" importada em {}",
        safe(&report.name),
        args.out.display()
    )?;
    writeln!(
        output,
        "pastas: {}  requests: {}  exemplos: {}",
        report.folders, report.requests, report.examples
    )?;
    if !report.environments.is_empty() {
        writeln!(output, "ambientes: {}", report.environments.join(", "))?;
    }
    if report.scripts > 0 {
        writeln!(
            output,
            "scripts: {} (vieram de fora: leia antes de rodar)",
            report.scripts
        )?;
    }
    if report.warnings.is_empty() {
        return writeln!(output, "tudo foi convertido");
    }
    writeln!(
        output,
        "não convertido ou diferente ({}):",
        report.warnings.len()
    )?;
    for warning in &report.warnings {
        writeln!(
            output,
            "  {}: {}",
            safe(&warning.item),
            safe(&warning.message)
        )?;
    }
    Ok(())
}
