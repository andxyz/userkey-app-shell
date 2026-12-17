mod bundle;
mod config;
mod picker;
mod shell;
mod theme;

use std::{
    path::{Path, PathBuf},
    process::ExitCode,
};

use anyhow::{Result, bail};
use config::AppConfig;

const USAGE: &str = "\
Usage:
  userkey-app-shell bundle <app.toml> [--install]   Build dist/<name> AppShell.app; --install copies it to ~/Applications
  userkey-app-shell run <app.toml>                  Open the app without bundling it
  userkey-app-shell themes                          List the theme names";

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("userkey-app-shell: {error:#}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<()> {
    if let Some(path) = bundled_config() {
        shell::run(AppConfig::load(&path)?);
        return Ok(());
    }
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["run", path] => shell::run(AppConfig::load(Path::new(path))?),
        ["bundle", path] => bundle::bundle(Path::new(path), false)?,
        ["bundle", path, "--install"] => bundle::bundle(Path::new(path), true)?,
        ["themes"] => {
            for name in theme::Themes::user().names() {
                println!("{name}");
            }
        }
        _ => bail!("expected a command\n\n{USAGE}"),
    }
    Ok(())
}

fn bundled_config() -> Option<PathBuf> {
    let contents = std::env::current_exe().ok()?.parent()?.parent()?.to_owned();
    Some(contents.join("Resources").join(bundle::CONFIG_FILE)).filter(|path| path.is_file())
}
