//! Modo de medida, fora do binário publicado.
//!
//! `SENDBENCH_MEASURE=<pasta> sendbench-app` abre a coleção sem diálogo, deixa
//! `app/src/lib/Measure.ts` medir a tela, imprime o JSON e sai.

use std::path::Path;
use std::time::Duration;

use sendbench_core::variables::overrides_from_env;
use serde_json::Value;
use tauri::utils::config::BackgroundThrottlingPolicy;
use tauri::{AppHandle, Context, Runtime, State, Wry, plugin};

use crate::commands::collection::OpenedCollection;
use crate::workspace::Workspace;

const FOLDER_VAR: &str = "SENDBENCH_MEASURE";
const TIME_LIMIT: Duration = Duration::from_secs(180);

/// Só muda algo com `SENDBENCH_MEASURE`. Sem isso o app abre como sempre.
pub fn setup(
    builder: tauri::Builder<Wry>,
    mut context: Context<Wry>,
) -> (tauri::Builder<Wry>, Context<Wry>) {
    if std::env::var_os(FOLDER_VAR).is_none() {
        return (builder, context);
    }
    std::thread::spawn(|| {
        std::thread::sleep(TIME_LIMIT);
        eprintln!("a medida não terminou em {} s", TIME_LIMIT.as_secs());
        std::process::exit(1);
    });
    for window in &mut context.config_mut().app.windows {
        // Com a tela bloqueada o WebKit suspende o JavaScript por padrão.
        window.background_throttling = Some(BackgroundThrottlingPolicy::Disabled);
        // Janela coberta para de desenhar no meio da medida.
        window.always_on_top = true;
    }
    let flag = plugin::Builder::<Wry, ()>::new("measure")
        .js_init_script("window.__SENDBENCH_MEASURE__ = true;")
        .build();
    (builder.plugin(flag), context)
}

#[tauri::command(rename_all = "snake_case")]
pub async fn measure_open(workspace: State<'_, Workspace>) -> Result<OpenedCollection, String> {
    let folder = std::env::var_os(FOLDER_VAR).ok_or("falta SENDBENCH_MEASURE")?;
    workspace.open(Path::new(&folder), overrides_from_env(std::env::vars_os()))
}

#[tauri::command(rename_all = "snake_case")]
pub async fn measure_report<R: Runtime>(app: AppHandle<R>, report: Value, failed: bool) {
    println!("{report:#}");
    app.exit(i32::from(failed));
}
