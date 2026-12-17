use std::{
    collections::BTreeSet,
    fs,
    path::{Path, PathBuf},
};

use anyhow::{Context as _, Result, bail};
use gpui_libghostty::{TerminalColor, TerminalTheme};
use include_dir::{Dir, include_dir};

use crate::config;

static BUILT_IN: Dir = include_dir!("$CARGO_MANIFEST_DIR/themes/ghostty");

const GHOSTTY_DEFAULT: TerminalTheme = TerminalTheme::new(
    hex(0x282c34),
    hex(0xffffff),
    [
        hex(0x1d1f21),
        hex(0xcc6666),
        hex(0xb5bd68),
        hex(0xf0c674),
        hex(0x81a2be),
        hex(0xb294bb),
        hex(0x8abeb7),
        hex(0xc5c8c6),
        hex(0x666666),
        hex(0xd54e53),
        hex(0xb9ca4a),
        hex(0xe7c547),
        hex(0x7aa6da),
        hex(0xc397d8),
        hex(0x70c0b1),
        hex(0xeaeaea),
    ],
);

const fn hex(rgb: u32) -> TerminalColor {
    TerminalColor::new((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8)
}

#[derive(Clone, Debug)]
pub struct Themes {
    config_dirs: Vec<PathBuf>, // in the order Ghostty reads them
}

impl Themes {
    pub fn user() -> Self {
        Self {
            config_dirs: vec![
                config::config_dir().join("ghostty"),
                config::home().join("Library/Application Support/com.mitchellh.ghostty"),
            ],
        }
    }

    pub fn load(&self, name: &str, dark: bool) -> Result<TerminalTheme> {
        let mut theme = GHOSTTY_DEFAULT;
        apply(&mut theme, &self.read(variant(name, dark)?)?);
        Ok(theme)
    }

    fn read(&self, name: &str) -> Result<String> {
        if Path::new(name).is_absolute() {
            return fs::read_to_string(name).with_context(|| format!("read theme {name}"));
        }
        if name.is_empty() || name.contains('/') {
            bail!("theme {name:?} must be a theme name or an absolute path");
        }
        if let Ok(text) = fs::read_to_string(self.user_dir().join(name)) {
            return Ok(text);
        }
        BUILT_IN
            .get_file(name)
            .and_then(|file| file.contents_utf8())
            .map(str::to_owned)
            .with_context(|| {
                format!("no theme named {name:?}; run `userkey-app-shell themes` for a list")
            })
    }

    fn user_dir(&self) -> PathBuf {
        self.config_dirs[0].join("themes")
    }

    pub fn names(&self) -> Vec<String> {
        let user = fs::read_dir(self.user_dir())
            .into_iter()
            .flatten()
            .flatten()
            .filter(|entry| entry.path().is_file())
            .filter_map(|entry| entry.file_name().into_string().ok())
            .filter(|name| !name.starts_with('.'));
        let built_in = BUILT_IN
            .files()
            .filter_map(|file| file.path().to_str().map(str::to_owned));
        let mut names: Vec<_> = user
            .chain(built_in)
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect();
        names.sort_by_key(|name| name.to_lowercase());
        names
    }

    pub fn resolve(&self, choices: &[Option<&str>], dark: bool) -> TerminalTheme {
        for name in choices.iter().flatten() {
            match self.load(name, dark) {
                Ok(theme) => return theme,
                Err(error) => eprintln!("userkey-app-shell: {error:#}"),
            }
        }
        self.ghostty_config_theme(dark)
    }

    fn ghostty_config_theme(&self, dark: bool) -> TerminalTheme {
        let text = self
            .config_dirs
            .iter()
            .flat_map(|dir| [dir.join("config"), dir.join("config.ghostty")])
            .filter_map(|file| fs::read_to_string(file).ok())
            .collect::<Vec<_>>()
            .join("\n");
        let name = settings(&text)
            .filter(|(key, _)| *key == "theme")
            .last()
            .map(|(_, value)| value)
            .filter(|value| !value.is_empty());
        let mut theme = match name.map(|name| self.load(name, dark)) {
            Some(Ok(theme)) => theme,
            Some(Err(error)) => {
                eprintln!("userkey-app-shell: in the Ghostty config: {error:#}");
                GHOSTTY_DEFAULT
            }
            None => GHOSTTY_DEFAULT,
        };
        apply(&mut theme, &text); // the config can also set single colors
        theme
    }
}

fn variant(name: &str, dark: bool) -> Result<&str> {
    let (mut light_name, mut dark_name) = (None, None);
    for part in name.split(',').map(str::trim) {
        if let Some(value) = part.strip_prefix("light:") {
            light_name = Some(value.trim());
        } else if let Some(value) = part.strip_prefix("dark:") {
            dark_name = Some(value.trim());
        }
    }
    match (light_name, dark_name) {
        (None, None) => Ok(name.trim()),
        (Some(light_name), Some(dark_name)) => Ok(if dark { dark_name } else { light_name }),
        _ => bail!("theme {name:?} needs both light: and dark:"),
    }
}

fn settings(text: &str) -> impl Iterator<Item = (&str, &str)> {
    text.lines()
        .map(str::trim)
        .filter(|line| !line.starts_with('#'))
        .filter_map(|line| line.split_once('='))
        .map(|(key, value)| (key.trim(), value.trim().trim_matches('"')))
}

fn apply(theme: &mut TerminalTheme, text: &str) {
    for (key, value) in settings(text) {
        match key {
            "background" => set(&mut theme.background, value),
            "foreground" => set(&mut theme.foreground, value),
            "palette" => {
                if let Some((index, color)) = value.split_once('=')
                    && let Ok(index) = index.trim().parse::<usize>()
                    && let Some(slot) = theme.palette.get_mut(index)
                {
                    set(slot, color.trim());
                }
            }
            _ => {}
        }
    }
}

fn set(slot: &mut TerminalColor, value: &str) {
    if let Some(color) = parse_color(value) {
        *slot = color;
    }
}

fn parse_color(value: &str) -> Option<TerminalColor> {
    let digits = value.strip_prefix('#').unwrap_or(value);
    let number = u32::from_str_radix(digits, 16).ok()?;
    match digits.len() {
        6 => Some(hex(number)),
        3 => Some(TerminalColor::new(
            (number >> 8) as u8 * 17,
            (number >> 4 & 15) as u8 * 17,
            (number & 15) as u8 * 17,
        )),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn themes(files: &[(&str, &str)]) -> (tempfile::TempDir, Themes) {
        let dir = tempfile::tempdir().unwrap();
        for (path, text) in files {
            let path = dir.path().join(path);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        }
        let themes = Themes {
            config_dirs: vec![dir.path().join("ghostty")],
        };
        (dir, themes)
    }

    #[test]
    fn every_built_in_theme_sets_every_color() {
        let mut count = 0;
        for file in BUILT_IN.files() {
            let text = file.contents_utf8().unwrap();
            let colors = settings(text)
                .filter(|(key, value)| match *key {
                    "background" | "foreground" => parse_color(value).is_some(),
                    "palette" => value
                        .split_once('=')
                        .is_some_and(|(_, color)| parse_color(color).is_some()),
                    _ => false,
                })
                .count();
            assert_eq!(colors, 18, "{}", file.path().display());
            count += 1;
        }
        assert_eq!(count, 819);
    }

    #[test]
    fn a_built_in_theme_loads_its_colors() {
        let (_dir, themes) = themes(&[]);
        let theme = themes.load("One Half Dark", true).unwrap();
        assert_eq!(theme.background, hex(0x282c34));
        assert_eq!(theme.foreground, hex(0xdcdfe4));
        assert_eq!(theme.palette[1], hex(0xe06c75));
        assert_eq!(theme.palette[15], hex(0xdcdfe4));
    }

    #[test]
    fn user_themes_win_and_are_listed_once() {
        let (_dir, themes) = themes(&[
            ("ghostty/themes/One Half Dark", "background = #123"),
            ("ghostty/themes/Mine", "background = 010203"),
        ]);
        let theme = themes.load("One Half Dark", true).unwrap();
        assert_eq!(theme.background, hex(0x112233));
        let names = themes.names();
        assert_eq!(names.len(), 820);
        assert!(names.iter().any(|name| name == "Mine"));
    }

    #[test]
    fn light_and_dark_pairs_follow_the_system() {
        let (_dir, themes) = themes(&[]);
        let pair = "light:One Half Light, dark:One Half Dark";
        for (dark, name) in [(true, "One Half Dark"), (false, "One Half Light")] {
            assert_eq!(
                themes.load(pair, dark).unwrap(),
                themes.load(name, dark).unwrap()
            );
        }
        assert!(themes.load("light:One Half Light", true).is_err());
    }

    #[test]
    fn names_cannot_leave_the_theme_directory() {
        let (_dir, themes) = themes(&[("ghostty/config", "background = #000000")]);
        assert!(themes.load("../config", true).is_err());
        assert!(themes.load("", true).is_err());
    }

    #[test]
    fn choices_come_before_the_ghostty_config() {
        let (_dir, themes) = themes(&[(
            "ghostty/config",
            "# theme = Nord\ntheme = One Half Light\nforeground = #010203\n",
        )]);
        let load = |name| themes.load(name, true).unwrap();
        assert_eq!(
            themes.resolve(&[Some("Dracula"), Some("Nord")], true),
            load("Dracula")
        );
        assert_eq!(themes.resolve(&[None, Some("Nord")], true), load("Nord"));
        assert_eq!(
            themes.resolve(&[Some("No Such Theme"), Some("Nord")], true),
            load("Nord")
        );
        let mut from_config = load("One Half Light");
        from_config.foreground = hex(0x010203);
        assert_eq!(themes.resolve(&[None, None], true), from_config);
    }

    #[test]
    fn without_any_config_ghostty_defaults_apply() {
        let (_dir, themes) = themes(&[]);
        assert_eq!(themes.resolve(&[None], true), GHOSTTY_DEFAULT);
    }
}
