# app-shell

app-shell runs a terminal program as its own macOS app. Each app has its own name and
Dock icon.

[GPUI](https://gpui.rs) draws the window and [libghostty](https://ghostty.org) draws the
terminal. You do not need Ghostty.app.

All apps use the same binary. A small TOML file sets the program to run and the name of
the app.

## Build htop.app

Install these first:

- [mise](https://mise.jdx.dev)
- the Xcode Command Line Tools
- htop (`brew install htop`)

Then run:

```sh
mise install
mise exec -- cargo run --release -- bundle apps/htop.toml --install
```

`mise install` gets the versions of Rust and Zig that this repo uses. `bundle` writes
`dist/htop.app`, and `--install` copies it to `~/Applications`. The first build takes a few
minutes because it compiles libghostty.

## Make another app

1. Copy `apps/htop.toml` to a new file.
2. Change the values:

   ```toml
   name = "lazygit"
   bundle_id = "local.app-shell.lazygit"
   command = "lazygit"
   path = ["/opt/homebrew/bin"]
   cwd = "~/code"
   ```

3. Run `bundle` on the new file.

| Key | Meaning |
|---|---|
| `name` | The name in the Dock, the menu bar and Finder. Required |
| `bundle_id` | A unique ID for the app. Required |
| `command` | The command to run. `/bin/sh` runs it, so arguments and `~` work. Required |
| `path` | Directories to add to `PATH`. Finder does not give an app the `PATH` of your shell |
| `cwd` | The starting directory. Default `~` |
| `icon` | A `.png` or `.icns` file, relative to the TOML file. A 1024 × 1024 `.png` works best |
| `version` | Default `1.0.0` |
| `width`, `height` | The window size. Default 1000 × 700 |
| `[plist]` | Other `Info.plist` keys. They replace generated keys of the same name |

To try a file without a bundle, use `run`:

```sh
mise exec -- cargo run --release -- run apps/htop.toml
```

When the program exits, the app quits. If the program fails, the window stays open and
shows the error. The app takes fonts and other terminal settings from your Ghostty
config.

## Limits

- The signature is only good for the Mac that built the app. To share an app, sign it with a
  Developer ID and notarize it.
- Each app has one window. It has no tabs or splits.

## Licenses

The files in `themes/ghostty` come from
[iTerm2-Color-Schemes](https://github.com/mbadolato/iTerm2-Color-Schemes). Their license is
in `themes/LICENSE`.
