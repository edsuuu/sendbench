mod import;
mod mock;
mod report;
mod run;
mod send;
mod vars;

use std::process::ExitCode;

use clap::{Parser, Subcommand};

/// Coleções de API em arquivos: envia, roda, serve de mock e importa.
#[derive(Parser)]
#[command(name = "requisita", version)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Envia uma request e mostra a resposta
    Send(send::SendArgs),
    /// Roda a coleção ou uma pasta dela, com os testes
    ///
    /// Saída 0 se tudo passou, 1 se algo falhou e 2, sem enviar nada, se nem tudo
    /// pode rodar. O relatório não traz headers nem corpos e mascara segredos.
    Run(run::RunArgs),
    /// Serve os exemplos salvos nas requests, só em 127.0.0.1
    Mock(mock::MockArgs),
    /// Importa do Postman (v2.1) ou do Insomnia (v5) para uma pasta nova
    Import(import::ImportArgs),
}

#[tokio::main]
async fn main() -> ExitCode {
    match Cli::parse().command {
        Command::Send(args) => send::run(args).await,
        Command::Run(args) => run::run(args).await,
        Command::Mock(args) => mock::run(args).await,
        Command::Import(args) => import::run(args),
    }
}
