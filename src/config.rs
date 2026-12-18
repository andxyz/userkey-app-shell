use std::{
    fs,
    path::{Path, PathBuf},
};

use anyhow::{Context as _, Result, ensure};
use serde::{Deserialize, Serialize};

const WRAPPER: &str = r#"/bin/sh -c "$1"
status=$?
case $status-$2 in
0- | 130-) ;;
*)
    printf '\n%s\nexited with status %s. Press Return to close.' "$1" "$status"
    read -r _
    ;;
esac
exit "$status""#; // 130 is Ctrl-C

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AppConfig {
    pub name: String,
    pub bundle_id: String,
    pub command: String,
    pub theme: Option<String>,
    pub icon: Option<PathBuf>, // relative to the TOML file
    #[serde(default)]
    pub path: Vec<String>,
    #[serde(default = "default_version")]
    pub version: String,
    #[serde(default = "default_cwd")]
    pub cwd: String,
    #[serde(default = "default_width")]
    pub width: f32,
    #[serde(default = "default_height")]
    pub height: f32,
    #[serde(default)]
    pub wait_after_command: bool,
    #[serde(default)]
    pub plist: toml::Table, // replaces generated Info.plist keys
}

fn default_version() -> String {
    "1.0.0".into()
}
fn default_cwd() -> String {
    "~".into()
}
fn default_width() -> f32 {
    1000.0
}
fn default_height() -> f32 {
    700.0
}

impl AppConfig {
    pub fn load(path: &Path) -> Result<Self> {
        let text = fs::read_to_string(path).with_context(|| format!("read {}", path.display()))?;
        Self::parse(&text).with_context(|| format!("in {}", path.display()))
    }

    pub fn parse(text: &str) -> Result<Self> {
        let config: Self = toml::from_str(text)?;
        ensure!(
            !config.name.is_empty()
                && !config.name.starts_with('.')
                && !config.name.contains(['/', ':', '\0']),
            "name {:?} must be a plain file name",
            config.name
        );
        ensure!(
            config
                .bundle_id
                .starts_with(|c: char| c.is_ascii_alphanumeric())
                && config
                    .bundle_id
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-'),
            "bundle_id {:?} may only use letters, digits, '.' and '-'",
            config.bundle_id
        );
        ensure!(!config.command.trim().is_empty(), "command is empty");
        Ok(config)
    }

    pub fn app_name(&self) -> String {
        format!("{} AppShell", self.name)
    }

    pub fn search_path(&self) -> String {
        let inherited =
            std::env::var("PATH").unwrap_or_else(|_| "/usr/bin:/bin:/usr/sbin:/sbin".into());
        self.path
            .iter()
            .map(|dir| expand_home(dir).to_string_lossy().into_owned())
            .chain([inherited])
            .collect::<Vec<_>>()
            .join(":")
    }

    pub fn command_line(&self) -> String {
        format!(
            "/usr/bin/env PATH={} /bin/sh -c {} sh {}{}", // Ghostty's `exec -l` needs a program first
            shell_quote(&self.search_path()),
            shell_quote(WRAPPER),
            shell_quote(&self.command),
            if self.wait_after_command { " wait" } else { "" }
        )
    }

    pub fn working_directory(&self) -> PathBuf {
        expand_home(&self.cwd)
    }
}

fn shell_quote(text: &str) -> String {
    format!("'{}'", text.replace('\'', r"'\''"))
}

pub fn home() -> PathBuf {
    std::env::home_dir().unwrap_or_else(|| "/".into())
}

pub fn expand_home(path: &str) -> PathBuf {
    match path.strip_prefix('~') {
        Some("") => home(),
        Some(rest) if rest.starts_with('/') => home().join(&rest[1..]),
        _ => path.into(),
    }
}

pub fn config_dir() -> PathBuf {
    std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|dir| dir.is_absolute())
        .unwrap_or_else(|| home().join(".config"))
}

#[derive(Debug, Default, Deserialize, Serialize)]
pub struct Saved {
    pub theme: Option<String>,
}

impl Saved {
    fn path(dir: &Path, bundle_id: &str) -> PathBuf {
        dir.join("userkey-app-shell")
            .join(format!("{bundle_id}.toml"))
    }

    pub fn load(dir: &Path, bundle_id: &str) -> Self {
        fs::read_to_string(Self::path(dir, bundle_id))
            .ok()
            .and_then(|text| toml::from_str(&text).ok())
            .unwrap_or_default()
    }

    pub fn store(&self, dir: &Path, bundle_id: &str) -> Result<()> {
        let path = Self::path(dir, bundle_id);
        fs::create_dir_all(path.parent().expect("state file has a parent"))?;
        fs::write(&path, toml::to_string(self)?)
            .with_context(|| format!("write {}", path.display()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MINIMAL: &str =
        "name = 'htop'\nbundle_id = 'local.userkey-app-shell.htop'\ncommand = 'htop'\n";

    #[test]
    fn optional_keys_have_defaults() {
        let config = AppConfig::parse(MINIMAL).unwrap();
        assert_eq!(config.app_name(), "htop AppShell");
        assert_eq!(config.version, "1.0.0");
        assert_eq!(config.working_directory(), home());
        assert_eq!((config.width, config.height), (1000.0, 700.0));
        assert!(config.theme.is_none() && config.path.is_empty() && config.plist.is_empty());
        assert!(!config.wait_after_command);
    }

    #[test]
    fn bad_names_ids_and_keys_are_rejected() {
        for (from, to) in [
            ("name = 'htop'", "name = ''"),
            ("name = 'htop'", "name = '../htop'"),
            ("name = 'htop'", "name = '.htop'"),
            ("local.userkey-app-shell.htop", "../htop"),
            ("local.userkey-app-shell.htop", "a b"),
            ("command = 'htop'", "command = ' '"),
            ("command = 'htop'", "command = 'htop'\ncomand = 'typo'"),
        ] {
            let text = MINIMAL.replace(from, to);
            assert!(AppConfig::parse(&text).is_err(), "accepted: {text}");
        }
    }

    fn run_like_ghostty(command: &str) -> (Option<i32>, String) {
        run_like_ghostty_with(command, false)
    }

    fn run_like_ghostty_with(command: &str, wait_after_command: bool) -> (Option<i32>, String) {
        let mut config = AppConfig::parse(MINIMAL).unwrap();
        config.command = command.into();
        config.wait_after_command = wait_after_command;
        config.path = vec!["/a dir/with 'quotes'".into()];
        let output = std::process::Command::new("/bin/bash")
            .args(["--noprofile", "--norc", "-c"])
            .arg(format!("exec -l {}", config.command_line()))
            .stdin(std::process::Stdio::null())
            .output()
            .unwrap();
        let stdout = String::from_utf8(output.stdout).unwrap();
        (output.status.code(), stdout)
    }

    #[test]
    fn the_command_line_survives_a_shell() {
        let (status, stdout) = run_like_ghostty(r#"printf '%s|' "it's" "$PATH""#);
        assert_eq!(status, Some(0));
        assert!(
            stdout.starts_with("it's|/a dir/with 'quotes':"),
            "{stdout:?}"
        );
        assert!(!stdout.contains("Press Return"));
    }

    #[test]
    fn only_a_failed_command_keeps_the_window_open() {
        let (status, stdout) = run_like_ghostty("no-such-program");
        assert_eq!(status, Some(127));
        assert!(stdout.contains("status 127. Press Return"), "{stdout:?}");
        assert_eq!(run_like_ghostty("exit 130"), (Some(130), String::new()));
    }

    #[test]
    fn wait_after_command_keeps_the_window_open_after_any_exit() {
        let text = format!("{MINIMAL}wait_after_command = true\n");
        assert!(AppConfig::parse(&text).unwrap().wait_after_command);
        for (command, status) in [("true", 0), ("exit 130", 130), ("exit 3", 3)] {
            let (code, stdout) = run_like_ghostty_with(command, true);
            assert_eq!(code, Some(status));
            assert!(
                stdout.contains(&format!("status {status}. Press Return")),
                "{stdout:?}"
            );
        }
    }

    #[test]
    fn the_saved_theme_round_trips() {
        let dir = tempfile::tempdir().unwrap();
        assert!(Saved::load(dir.path(), "a.b").theme.is_none());
        let saved = Saved {
            theme: Some("One Half Dark".into()),
        };
        saved.store(dir.path(), "a.b").unwrap();
        assert_eq!(Saved::load(dir.path(), "a.b").theme, saved.theme);
        assert!(Saved::load(dir.path(), "other").theme.is_none());
    }
}
