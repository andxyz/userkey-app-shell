mod config;
mod shell;

use std::{path::Path, process::ExitCode};

use anyhow::{Result, bail};
use config::AppConfig;

const USAGE: &str = "\
Usage:
  app-shell run <app.toml>   Open the app";

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("app-shell: {error:#}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["run", path] => shell::run(AppConfig::load(Path::new(path))?),
        _ => bail!("expected a command\n\n{USAGE}"),
    }
    Ok(())
}
