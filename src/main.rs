mod bundle;
mod config;
mod theme;

use std::{path::Path, process::ExitCode};

use anyhow::{Result, bail};
use bundle::Options;

const USAGE: &str = "\
Usage:
  userkey-app-shell bundle <app.toml> [--install] [--personal]
      Build dist/<name> AppShell.app; --install copies it to ~/Applications;
      --personal leaves out the credits, for an app that never leaves this Mac
  userkey-app-shell run <app.toml>   Build the app in target/run and open it
  userkey-app-shell themes           List the theme names";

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
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["run", path] => bundle::run(Path::new(path))?,
        ["bundle", path, ref flags @ ..] => {
            let mut options = Options::default();
            for flag in flags {
                match *flag {
                    "--install" => options.install = true,
                    "--personal" => options.personal = true,
                    _ => bail!("unknown option {flag}\n\n{USAGE}"),
                }
            }
            bundle::bundle(Path::new(path), options)?;
        }
        ["themes"] => {
            for name in theme::Themes::user().names() {
                println!("{name}");
            }
        }
        _ => bail!("expected a command\n\n{USAGE}"),
    }
    Ok(())
}
