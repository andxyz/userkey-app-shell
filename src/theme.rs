use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::Write as _,
    path::{Path, PathBuf},
};

use anyhow::{Context as _, Result, bail};
use flate2::{Compression, write::DeflateEncoder};
use include_dir::{Dir, include_dir};

use crate::config;

static BUILT_IN: Dir = include_dir!("$CARGO_MANIFEST_DIR/themes/ghostty");

#[derive(Clone, Debug)]
pub struct Themes {
    user_dir: PathBuf,
}

impl Themes {
    pub fn user() -> Self {
        Self {
            user_dir: config::config_dir().join("ghostty/themes"),
        }
    }

    /// Checks a theme value as the app resolves it: a name, an absolute path, or `light:X,dark:Y`.
    pub fn check(&self, value: &str) -> Result<()> {
        for name in variants(value)? {
            self.check_name(name)?;
        }
        Ok(())
    }

    fn check_name(&self, name: &str) -> Result<()> {
        if Path::new(name).is_absolute() {
            fs::metadata(name).with_context(|| format!("read theme {name}"))?;
            return Ok(());
        }
        if name.is_empty() || name.contains('/') {
            bail!("theme {name:?} must be a theme name or an absolute path");
        }
        if self.user_dir.join(name).is_file() || BUILT_IN.get_file(name).is_some() {
            return Ok(());
        }
        bail!("no theme named {name:?}; run `userkey-app-shell themes` for a list")
    }

    pub fn names(&self) -> Vec<String> {
        let user = fs::read_dir(&self.user_dir)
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
}

/// The built-in themes as a JSON object of name to text, compressed as raw DEFLATE. The app reads it
/// with `NSData.decompressed(using: .zlib)`.
pub fn built_in_blob() -> Result<Vec<u8>> {
    let themes: BTreeMap<&str, &str> = BUILT_IN
        .files()
        .filter_map(|file| Some((file.path().to_str()?, file.contents_utf8()?)))
        .collect();
    let mut encoder = DeflateEncoder::new(Vec::new(), Compression::best());
    serde_json::to_writer(&mut encoder, &themes)?;
    encoder.flush()?;
    Ok(encoder.finish()?)
}

fn variants(value: &str) -> Result<Vec<&str>> {
    let (mut light, mut dark) = (None, None);
    for part in value.split(',').map(str::trim) {
        if let Some(name) = part.strip_prefix("light:") {
            light = Some(name.trim());
        } else if let Some(name) = part.strip_prefix("dark:") {
            dark = Some(name.trim());
        }
    }
    match (light, dark) {
        (None, None) => Ok(vec![value.trim()]),
        (Some(light), Some(dark)) => Ok(vec![light, dark]),
        _ => bail!("theme {value:?} needs both light: and dark:"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use flate2::read::DeflateDecoder;

    fn themes(files: &[(&str, &str)]) -> (tempfile::TempDir, Themes) {
        let dir = tempfile::tempdir().unwrap();
        for (path, text) in files {
            let path = dir.path().join(path);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        }
        let themes = Themes {
            user_dir: dir.path().join("ghostty/themes"),
        };
        (dir, themes)
    }

    fn is_color(value: &str) -> bool {
        let digits = value.trim().trim_matches('"');
        let digits = digits.strip_prefix('#').unwrap_or(digits);
        matches!(digits.len(), 3 | 6) && u32::from_str_radix(digits, 16).is_ok()
    }

    #[test]
    fn every_built_in_theme_sets_every_color() {
        let mut count = 0;
        for file in BUILT_IN.files() {
            let colors = file
                .contents_utf8()
                .unwrap()
                .lines()
                .filter_map(|line| line.split_once('='))
                .filter(|(key, value)| match key.trim() {
                    "background" | "foreground" => is_color(value),
                    "palette" => value.split_once('=').is_some_and(|(_, color)| is_color(color)),
                    _ => false,
                })
                .count();
            assert_eq!(colors, 18, "{}", file.path().display());
            count += 1;
        }
        assert_eq!(count, 819);
    }

    #[test]
    fn the_blob_holds_every_built_in_theme() {
        let blob = built_in_blob().unwrap();
        let themes: BTreeMap<String, String> =
            serde_json::from_reader(DeflateDecoder::new(&blob[..])).unwrap();
        assert_eq!(themes.len(), 819);
        assert!(themes["One Half Dark"].contains("background = #282c34"));
        assert!(blob.len() < 150_000, "{} bytes", blob.len());
    }

    #[test]
    fn user_themes_are_found_and_listed_once() {
        let (_dir, themes) = themes(&[
            ("ghostty/themes/One Half Dark", "background = #123"),
            ("ghostty/themes/Mine", "background = 010203"),
        ]);
        themes.check("Mine").unwrap();
        let names = themes.names();
        assert_eq!(names.len(), 820);
        assert!(names.iter().any(|name| name == "Mine"));
    }

    #[test]
    fn theme_values_are_checked() {
        let (dir, themes) = themes(&[("ghostty/config", "background = #000000")]);
        themes.check("One Half Dark").unwrap();
        themes.check("light:One Half Light, dark:One Half Dark").unwrap();
        themes.check(dir.path().join("ghostty/config").to_str().unwrap()).unwrap();
        for bad in ["", "../config", "No Such Theme", "light:One Half Light", "light:Nope,dark:Nord"] {
            assert!(themes.check(bad).is_err(), "accepted: {bad:?}");
        }
    }
}
