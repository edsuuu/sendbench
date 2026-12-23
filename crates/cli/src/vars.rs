use clap::Args;
use requisita_core::model::Variables;
use requisita_core::variables::overrides_from_env;

#[derive(Args)]
pub struct VarArgs {
    /// Ambiente da coleção
    #[arg(long)]
    pub env: Option<String>,
    /// Variável no formato nome=valor. Para segredo use REQUISITA_VAR_<nome>
    #[arg(long = "var", value_name = "NOME=VALOR", value_parser = parse_pair)]
    vars: Vec<(String, String)>,
}

impl VarArgs {
    /// `REQUISITA_VAR_<nome>` primeiro; `--var` ganha.
    pub fn overrides(&self) -> Variables {
        let mut overrides = overrides_from_env(std::env::vars_os());
        overrides.extend(self.vars.iter().cloned());
        overrides
    }
}

fn parse_pair(text: &str) -> Result<(String, String), String> {
    match text.split_once('=') {
        Some((name, value)) if !name.is_empty() => Ok((name.to_owned(), value.to_owned())),
        _ => Err("use nome=valor".to_owned()),
    }
}
