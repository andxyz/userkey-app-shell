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
    theme::Themes,
};

pub const CONFIG_FILE: &str = "app.toml"; // in Contents/Resources
pub const LICENSES: &str = "Licenses"; // in Contents/Resources

static THIRD_PARTY: Dir = include_dir!("$CARGO_MANIFEST_DIR/licenses");

pub fn resource(name: &str) -> Option<PathBuf> {
    let contents = std::env::current_exe().ok()?.parent()?.parent()?.to_owned();
    Some(contents.join("Resources").join(name)).filter(|path| path.exists())
}

pub fn bundle(config_path: &Path, install: bool) -> Result<()> {
    if cfg!(debug_assertions) {
        eprintln!("warning: this is a debug build; use `cargo run --release` for daily use");
    }
    let built = build(config_path, Path::new("dist"))?;
    println!("Built {}", built.display());
    if install {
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

fn build(config_path: &Path, output: &Path) -> Result<PathBuf> {
    let app = AppConfig::load(config_path)?;
    if let Some(theme) = &app.theme {
        for dark in [false, true] {
            Themes::user().load(theme, dark)?;
        }
    }
    if let Some(program) = missing_program(&app) {
        eprintln!("warning: {program:?} was not found; check `command` and `path`");
    }

    let bundle = output.join(format!("{}.app", app.app_name()));
    clear(&bundle, &app.bundle_id)?;
    let contents = bundle.join("Contents");
    let (macos, resources) = (contents.join("MacOS"), contents.join("Resources"));
    fs::create_dir_all(&macos)?;
    fs::create_dir_all(&resources)?;

    let plist = info_plist(&app)?; // written first, so `clear` accepts a half-built bundle
    Value::Dictionary(plist).to_file_xml(contents.join("Info.plist"))?;
    fs::copy(std::env::current_exe()?, macos.join(app.app_name()))
        .context("copy the executable")?;
    fs::copy(config_path, resources.join(CONFIG_FILE))?;
    write_licenses(&resources.join(LICENSES)).context("write the licenses")?;
    if let Some(icon) = &app.icon {
        let source = config_path.parent().unwrap_or(Path::new("")).join(icon);
        make_icon(&source, &resources.join("AppIcon.icns"))
            .with_context(|| format!("icon {}", source.display()))?;
    }
    let sign = ["--force", "--sign", "-"].map(Path::new); // "-" is an ad hoc signature
    tool("/usr/bin/codesign", sign.into_iter().chain([&*bundle]))?;
    Ok(bundle)
}

fn write_licenses(target: &Path) -> Result<()> {
    fs::create_dir_all(target)?;
    THIRD_PARTY.extract(target)?;
    fs::write(
        target.join("userkey-app-shell.txt"),
        include_str!("../LICENSE"),
    )?;
    fs::write(
        target.join("ghostty-themes.txt"),
        include_str!("../themes/LICENSE"),
    )?;
    Ok(())
}

fn info_plist(app: &AppConfig) -> Result<Dictionary> {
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
    for (key, value) in &app.plist {
        ensure!(
            !matches!(key.as_str(), "CFBundleExecutable" | "CFBundleIdentifier"),
            "[plist] cannot set {key}; use `name` or `bundle_id`"
        );
        plist.insert(key.clone(), plist_value(value)?);
    }
    Ok(plist)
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

    const APP: &str = "name = 'A & <B>'\nbundle_id = 'local.test'\ncommand = 'true'\n";

    fn write(dir: &Path, text: &str) -> PathBuf {
        let path = dir.join("test.toml");
        fs::write(&path, text).unwrap();
        path
    }

    #[test]
    fn a_bundle_is_signed_and_its_plist_is_escaped_and_extended() {
        let dir = tempfile::tempdir().unwrap();
        let config = write(
            dir.path(),
            &format!(
                "{APP}[plist]\nCFBundleVersion = '7'\nLSUIElement = true\nX = [1, {{ y = 2 }}]\n"
            ),
        );
        let bundle = build(&config, dir.path()).unwrap();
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
        assert!(
            bundle
                .join("Contents/Resources")
                .join(CONFIG_FILE)
                .is_file()
        );
        let licenses = bundle.join("Contents/Resources").join(LICENSES);
        for file in [
            "README.txt",
            "userkey-app-shell.txt",
            "ghostty-themes.txt",
            "crates.txt",
            "rust-std.txt",
            "native/ghostty.txt",
        ] {
            assert!(licenses.join(file).is_file(), "{file}");
        }

        build(&config, dir.path()).expect("the same app can be rebuilt");
    }

    #[test]
    fn another_app_is_never_replaced() {
        let dir = tempfile::tempdir().unwrap();
        build(&write(dir.path(), APP), dir.path()).unwrap();
        let other = write(dir.path(), &APP.replace("local.test", "local.other"));
        let error = build(&other, dir.path()).unwrap_err().to_string();
        assert!(error.contains("different app (local.test)"), "{error}");
    }

    #[test]
    fn mistakes_are_caught_before_anything_is_written() {
        let dir = tempfile::tempdir().unwrap();
        let theme = write(dir.path(), &format!("{APP}theme = 'No Such Theme'\n"));
        assert!(build(&theme, dir.path()).is_err());
        assert!(!dir.path().join("A & <B> AppShell.app").exists());

        let app = AppConfig::parse(&APP.replace("'true'", "'no-such-program -x'")).unwrap();
        assert_eq!(missing_program(&app), Some("no-such-program"));
        let app = AppConfig::parse(&format!("{APP}[plist]\nCFBundleIdentifier = 'x'\n")).unwrap();
        assert!(info_plist(&app).is_err());
    }
}
