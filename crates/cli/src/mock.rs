use std::convert::Infallible;
use std::error::Error;
use std::io::{self, Write};
use std::path::PathBuf;
use std::process::ExitCode;

use clap::Args;
use requisita_core::mock::{MockHit, serve};
use requisita_core::store::load_collection;

use crate::report::Mask;

#[derive(Args)]
pub struct MockArgs {
    /// Pasta da coleção, a que tem requisita.yaml
    collection: PathBuf,
    /// Porta em 127.0.0.1
    #[arg(long, default_value_t = 4010)]
    port: u16,
    /// Ambiente usado nas variáveis dos exemplos (sem o *.local.yaml)
    #[arg(long)]
    env: Option<String>,
}

/// Só volta se não conseguir ligar: saída 2.
pub async fn run(args: MockArgs) -> ExitCode {
    let Err(error) = serve_until_killed(args).await;
    eprintln!("erro: {error}");
    ExitCode::from(2)
}

async fn serve_until_killed(args: MockArgs) -> Result<Infallible, Box<dyn Error>> {
    let collection = load_collection(&args.collection)?;
    let safe = |text: &str| Mask::default().text(text);
    for problem in &collection.problems {
        eprintln!("aviso: {}: {}", safe(&problem.path), safe(&problem.message));
    }
    let mock = serve(collection, args.env, args.port, print_hit).await?;
    let mut output = io::stdout().lock();
    writeln!(output, "mock em http://{}", mock.addr)?;
    for route in &mock.routes {
        writeln!(output, "  {}", safe(route))?;
    }
    if mock.routes.is_empty() {
        eprintln!("aviso: nenhuma request tem exemplo salvo; tudo responde 404");
    }
    drop(output);
    // O Ctrl+C encerra o processo, e o mock junto.
    Ok(std::future::pending().await)
}

fn print_hit(hit: MockHit) {
    // Sem ninguém lendo a saída, o mock segue servindo.
    let _ = writeln!(io::stdout(), "{} {} {}", hit.method, hit.path, hit.status);
}
