//! Apoio a medidas e QA: `eco --port N` sobe o eco; `gera <n> <pasta>` cria
//! uma coleção com n requests.

use std::error::Error;
use std::fs;
use std::path::Path;

use sendbench_core::test_support::{bind, serve_echo};

const REQUESTS_PER_FOLDER: usize = 25;

fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    match args[..] {
        ["eco", "--port", port] => {
            let listener = bind(port.parse()?)?;
            println!("eco em http://{}", listener.local_addr()?);
            Ok(serve_echo(listener)?)
        }
        ["gera", count, folder] => generate(count.parse()?, Path::new(folder)),
        _ => Err("uso: apoio eco --port N | apoio gera <n> <pasta>".into()),
    }
}

fn generate(count: usize, root: &Path) -> Result<(), Box<dyn Error>> {
    fs::create_dir_all(root.join("environments"))?;
    fs::write(
        root.join("sendbench.yaml"),
        "format: 1\nname: Coleção gerada\n",
    )?;
    fs::write(
        root.join("environments/local.yaml"),
        "variables:\n  base: http://127.0.0.1:4131\n",
    )?;
    for index in 0..count {
        let folder = root.join(format!("pasta-{:03}", index / REQUESTS_PER_FOLDER));
        fs::create_dir_all(&folder)?;
        fs::write(
            folder.join(format!("request-{index:04}.yaml")),
            format!(
                "name: Request {index}\nseq: {index}\nmethod: GET\nurl: \"{{{{base}}}}/eco/{index}\"\n"
            ),
        )?;
    }
    Ok(())
}
