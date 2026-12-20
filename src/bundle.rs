use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};

use anyhow::{Context as _, Result, bail, ensure};
use include_dir::{Dir, include_dir};
use plist::{Dictionary, Value};

use crate::{
    config::{self, AppConfig},
    theme::{self, Themes},
};

const PLIST_KEY: &str = "UserkeyAppShell"; // the app reads its settings from this Info.plist key
const CREDITS: &[u8] = include_bytes!("../licenses/Credits.rtf");
const REPO: &str = env!("CARGO_MANIFEST_DIR");
static FISH_INTEGRATION: Dir = include_dir!("$CARGO_MANIFEST_DIR/build/ghostty/share/ghostty/shell-integration/fish");
const TERMINFO: &[u8] = include_bytes!("../build/ghostty/share/terminfo/78/xterm-ghostty");

#[derive(Clone, Debug, Default)]
pub struct Options {
    pub install: bool,
    pub personal: bool,
    pub app_binary: Option<PathBuf>, // the Swift app; tests give their own
}

/// Builds the app in `target/run` and starts its executable, so its messages show in this terminal.
pub fn run(config_path: &Path) -> Result<()> {
    let built = build(config_path, &Path::new(REPO).join("target/run"), &Options::default())?;
    let app = AppConfig::load(config_path)?;
    let status = Command::new(built.join("Contents/MacOS").join(app.app_name()))
        .status()
        .context("start the app")?;
    ensure!(status.success(), "the app exited with {status}");
    Ok(())
}

pub fn bundle(config_path: &Path, options: Options) -> Result<()> {
    let built = build(config_path, Path::new("dist"), &options)?;
    println!("Built {}", built.display());
    if options.personal {
        println!("This app has no credits. Keep it on this Mac.");
    }
    if options.install {
        let app = AppConfig::load(config_path)?;
        let target = config::home()
            .join("Applications")
            .join(built.file_name().expect("the bundle has a name"));
        clear(&target, &app.bundle_id)?;
        fs::create_dir_all(target.parent().expect("the target has a parent"))?;
        tool("/usr/bin/ditto", [&built, &target])?;
        println!("Installed {}", target.display());
    }
    Ok(())
}

fn app_binary(options: &Options) -> Result<PathBuf> {
    if let Some(binary) = &options.app_binary {
        return Ok(binary.clone());
    }
    ["out/Products/Release", "arm64-apple-macosx/release"]
        .iter()
        .map(|dir| Path::new(REPO).join(".build").join(dir).join("AppShell"))
        .find(|path| path.is_file())
        .context("the Swift app is not built; run `mise run app_build`")
}

fn build(config_path: &Path, output: &Path, options: &Options) -> Result<PathBuf> {
    let app = AppConfig::load(config_path)?;
    if let Some(theme) = &app.theme {
        Themes::user().check(theme)?;
    }
    let binary = app_binary(options)?;
    if let Some(program) = missing_program(&app) {
        eprintln!("warning: {program:?} was not found; check `command` and `path`");
    }

    let bundle = output.join(format!("{}.app", app.app_name()));
    clear(&bundle, &app.bundle_id)?;
    let contents = bundle.join("Contents");
    let (macos, resources) = (contents.join("MacOS"), contents.join("Resources"));
    fs::create_dir_all(&macos)?;
    fs::create_dir_all(&resources)?;

    let plist = info_plist(&app, options.personal)?; // written first, so `clear` accepts a half-built bundle
    Value::Dictionary(plist).to_file_xml(contents.join("Info.plist"))?;
    let executable = macos.join(app.app_name());
    fs::copy(&binary, &executable).with_context(|| format!("copy {}", binary.display()))?;
    tool("/usr/bin/strip", [Path::new("-x"), &executable])?;
    fs::write(resources.join("themes.deflate"), theme::built_in_blob()?)?;
    let terminfo = resources.join("terminfo/78");
    fs::create_dir_all(&terminfo)?;
    fs::write(terminfo.join("xterm-ghostty"), TERMINFO)?;
    let fish = resources.join("ghostty/shell-integration/fish");
    fs::create_dir_all(&fish)?;
    FISH_INTEGRATION.extract(&fish)?;
    if !options.personal {
        fs::write(resources.join("Credits.rtf"), CREDITS)?;
    }
    if let Some(icon) = &app.icon {
        let source = config_path.parent().unwrap_or(Path::new("")).join(icon);
        make_icon(&source, &resources.join("AppIcon.icns"))
            .with_context(|| format!("icon {}", source.display()))?;
    }
    let sign = ["--force", "--sign", "-"].map(Path::new); // "-" is an ad hoc signature
    tool("/usr/bin/codesign", sign.into_iter().chain([&*bundle]))?;
    Ok(bundle)
}

fn info_plist(app: &AppConfig, personal: bool) -> Result<Dictionary> {
    let name = app.app_name();
    let mut plist = Dictionary::new();
    for (key, value) in [
        ("CFBundleDevelopmentRegion", "en"),
        ("CFBundleDisplayName", &name),
        ("CFBundleExecutable", &name),
        ("CFBundleIdentifier", &app.bundle_id),
        ("CFBundleInfoDictionaryVersion", "6.0"),
        ("CFBundleName", &name),
        ("CFBundlePackageType", "APPL"),
        ("CFBundleShortVersionString", &app.version),
        ("CFBundleVersion", &app.version),
        ("LSMinimumSystemVersion", "13.0"),
    ] {
        plist.insert(key.into(), value.into());
    }
    if app.icon.is_some() {
        plist.insert("CFBundleIconFile".into(), "AppIcon".into());
    }
    plist.insert("NSHighResolutionCapable".into(), true.into());
    plist.insert(PLIST_KEY.into(), Value::Dictionary(app_settings(app, personal)));
    for (key, value) in &app.plist {
        ensure!(
            !matches!(key.as_str(), "CFBundleExecutable" | "CFBundleIdentifier" | PLIST_KEY),
            "[plist] cannot set {key}; use the keys of the TOML file"
        );
        plist.insert(key.clone(), plist_value(value)?);
    }
    Ok(plist)
}

fn app_settings(app: &AppConfig, personal: bool) -> Dictionary {
    let mut settings = Dictionary::new();
    settings.insert("CommandLine".into(), app.command_line().into());
    settings.insert("WorkingDirectory".into(), app.cwd.as_str().into());
    let path = app.path.iter().map(|dir| Value::from(dir.as_str())).collect();
    settings.insert("Path".into(), Value::Array(path));
    settings.insert("Width".into(), f64::from(app.width).into());
    settings.insert("Height".into(), f64::from(app.height).into());
    if let Some(theme) = &app.theme {
        settings.insert("Theme".into(), theme.as_str().into());
    }
    if let Some(shell) = app.shell_integration() {
        settings.insert("ShellIntegration".into(), shell.into());
    }
    settings.insert("Personal".into(), personal.into());
    settings
}

fn plist_value(value: &toml::Value) -> Result<Value> {
    Ok(match value {
        toml::Value::String(text) => text.as_str().into(),
        toml::Value::Integer(number) => (*number).into(),
        toml::Value::Float(number) => (*number).into(),
        toml::Value::Boolean(flag) => (*flag).into(),
        toml::Value::Array(items) => {
            Value::Array(items.iter().map(plist_value).collect::<Result<_>>()?)
        }
        toml::Value::Table(table) => {
            let mut dictionary = Dictionary::new();
            for (key, value) in table {
                dictionary.insert(key.clone(), plist_value(value)?);
            }
            Value::Dictionary(dictionary)
        }
        toml::Value::Datetime(_) => bail!("[plist] does not support dates"),
    })
}

fn clear(path: &Path, bundle_id: &str) -> Result<()> {
    if !path.exists() {
        return Ok(());
    }
    let found = Value::from_file(path.join("Contents/Info.plist"))
        .ok()
        .and_then(|plist| {
            let id = plist.as_dictionary()?.get("CFBundleIdentifier")?;
            id.as_string().map(str::to_owned)
        });
    ensure!(
        found.as_deref() == Some(bundle_id),
        "{} already exists and is a different app ({}); move it away or change `name`",
        path.display(),
        found.as_deref().unwrap_or("no bundle ID")
    );
    fs::remove_dir_all(path).with_context(|| format!("replace {}", path.display()))
}

fn missing_program(app: &AppConfig) -> Option<&str> {
    let program = app.command.split_whitespace().next()?; // a guess: ignores shell syntax
    let is_file = |path: PathBuf| path.is_file();
    let found = if program.contains('/') {
        is_file(config::expand_home(program))
    } else {
        app.path
            .iter()
            .map(String::as_str)
            .chain(["/usr/bin", "/bin", "/usr/sbin", "/sbin"])
            .any(|dir| is_file(config::expand_home(dir).join(program)))
    };
    (!found).then_some(program)
}

fn make_icon(source: &Path, target: &Path) -> Result<()> {
    match source.extension().and_then(|extension| extension.to_str()) {
        Some("icns") => {
            fs::copy(source, target)?;
        }
        Some("png") => {
            let iconset = target.with_extension("iconset");
            fs::create_dir_all(&iconset)?;
            for size in [16, 32, 128, 256, 512] {
                for (scale, suffix) in [(1, ""), (2, "@2x")] {
                    let pixels = (size * scale).to_string();
                    let file = iconset.join(format!("icon_{size}x{size}{suffix}.png"));
                    let resize = ["-z", &pixels, &pixels].map(Path::new);
                    let files = [source, Path::new("--out"), &file];
                    tool("/usr/bin/sips", resize.into_iter().chain(files))?;
                }
            }
            let convert = ["-c", "icns", "-o"].map(Path::new);
            let files = [target, &iconset];
            tool("/usr/bin/iconutil", convert.into_iter().chain(files))?;
            fs::remove_dir_all(&iconset)?;
        }
        _ => bail!("must be a .png or .icns file"),
    }
    Ok(())
}

fn tool(program: &str, args: impl IntoIterator<Item = impl AsRef<std::ffi::OsStr>>) -> Result<()> {
    let output = Command::new(program)
        .args(args)
        .output()
        .with_context(|| format!("run {program}"))?;
    ensure!(
        output.status.success(),
        "{program} failed: {}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const APP: &str = "name = 'A & <B>'\nbundle_id = 'local.test'\ncommand = 'fish -l'\n";

    fn write(dir: &Path, text: &str) -> PathBuf {
        let path = dir.join("test.toml");
        fs::write(&path, text).unwrap();
        path
    }

    /// A stand-in for the Swift app: any Mach-O executable that `strip` and `codesign` accept.
    fn options(dir: &Path, personal: bool) -> Options {
        let binary = dir.join("AppShell");
        fs::copy("/usr/bin/true", &binary).unwrap();
        Options {
            personal,
            app_binary: Some(binary),
            ..Options::default()
        }
    }

    fn settings(bundle: &Path) -> Dictionary {
        let plist = Value::from_file(bundle.join("Contents/Info.plist")).unwrap();
        plist.as_dictionary().unwrap()[PLIST_KEY]
            .as_dictionary()
            .unwrap()
            .clone()
    }

    #[test]
    fn a_bundle_is_signed_and_its_plist_is_escaped_and_extended() {
        let dir = tempfile::tempdir().unwrap();
        let config = write(
            dir.path(),
            &format!(
                "{APP}path = ['~/bin']\n[plist]\nCFBundleVersion = '7'\nLSUIElement = true\nX = [1, {{ y = 2 }}]\n"
            ),
        );
        let bundle = build(&config, dir.path(), &options(dir.path(), false)).unwrap();
        tool(
            "/usr/bin/plutil",
            [Path::new("-lint"), &bundle.join("Contents/Info.plist")],
        )
        .unwrap();
        let verify = ["--verify", "--strict"].map(Path::new);
        tool("/usr/bin/codesign", verify.into_iter().chain([&*bundle])).unwrap();

        let plist = Value::from_file(bundle.join("Contents/Info.plist")).unwrap();
        let plist = plist.as_dictionary().unwrap();
        assert_eq!(plist["CFBundleName"].as_string(), Some("A & <B> AppShell"));
        assert_eq!(plist["CFBundleVersion"].as_string(), Some("7"));
        assert_eq!(plist["LSUIElement"].as_boolean(), Some(true));
        assert_eq!(plist["X"].as_array().unwrap().len(), 2);
        assert!(bundle.join("Contents/MacOS/A & <B> AppShell").is_file());

        let settings = settings(&bundle);
        assert!(settings["CommandLine"].as_string().unwrap().contains("'fish -l'"));
        assert_eq!(settings["WorkingDirectory"].as_string(), Some("~"));
        assert_eq!(settings["Path"].as_array().unwrap()[0].as_string(), Some("~/bin"));
        assert_eq!(settings["ShellIntegration"].as_string(), Some("fish"));
        assert_eq!(settings["Personal"].as_boolean(), Some(false));

        let resources = bundle.join("Contents/Resources");
        for file in [
            "Credits.rtf",
            "themes.deflate",
            "terminfo/78/xterm-ghostty",
            "ghostty/shell-integration/fish/vendor_conf.d/ghostty-shell-integration.fish",
        ] {
            assert!(resources.join(file).is_file(), "{file}");
        }
        assert!(!resources.join("app.toml").exists());

        build(&config, dir.path(), &options(dir.path(), false)).expect("the same app can be rebuilt");
    }

    #[test]
    fn a_personal_bundle_has_no_credits() {
        let dir = tempfile::tempdir().unwrap();
        let bundle = build(&write(dir.path(), APP), dir.path(), &options(dir.path(), true)).unwrap();
        assert!(!bundle.join("Contents/Resources/Credits.rtf").exists());
        assert_eq!(settings(&bundle)["Personal"].as_boolean(), Some(true));
    }

    #[test]
    fn another_app_is_never_replaced() {
        let dir = tempfile::tempdir().unwrap();
        build(&write(dir.path(), APP), dir.path(), &options(dir.path(), false)).unwrap();
        let other = write(dir.path(), &APP.replace("local.test", "local.other"));
        let error = build(&other, dir.path(), &options(dir.path(), false))
            .unwrap_err()
            .to_string();
        assert!(error.contains("different app (local.test)"), "{error}");
    }

    #[test]
    fn mistakes_are_caught_before_anything_is_written() {
        let dir = tempfile::tempdir().unwrap();
        let theme = write(dir.path(), &format!("{APP}theme = 'No Such Theme'\n"));
        assert!(build(&theme, dir.path(), &options(dir.path(), false)).is_err());
        assert!(!dir.path().join("A & <B> AppShell.app").exists());

        let app = AppConfig::parse(&APP.replace("'fish -l'", "'no-such-program -x'")).unwrap();
        assert_eq!(missing_program(&app), Some("no-such-program"));
        for key in ["CFBundleIdentifier", PLIST_KEY] {
            let app = AppConfig::parse(&format!("{APP}[plist]\n{key} = 'x'\n")).unwrap();
            assert!(info_plist(&app, false).is_err(), "{key}");
        }
    }
}
