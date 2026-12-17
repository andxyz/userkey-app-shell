# app-shell

app-shell runs a terminal program in its own macOS window.

[GPUI](https://gpui.rs) draws the window and [libghostty](https://ghostty.org) draws the
terminal. You do not need Ghostty.app.

All apps use the same binary. A small TOML file sets the program to run and the name of
the app.

## Run htop

Install these first:

- [mise](https://mise.jdx.dev)
- the Xcode Command Line Tools
- htop (`brew install htop`)

Then run:

```sh
mise install
mise exec -- cargo run --release -- run apps/htop.toml
```

`mise install` gets the versions of Rust and Zig that this repo uses. The first build takes a
few minutes because it compiles libghostty.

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

3. Use `run` on the new file.

| Key | Meaning |
|---|---|
| `name` | The name in the title bar and the menus. Required |
| `bundle_id` | A unique ID for the app. Required |
| `command` | The command to run. `/bin/sh` runs it, so arguments and `~` work. Required |
| `path` | Directories to add to `PATH`. Finder does not give an app the `PATH` of your shell |
| `cwd` | The starting directory. Default `~` |
| `width`, `height` | The window size. Default 1000 × 700 |

When the program exits, the app quits. If the program fails, the window stays open and
shows the error. The app takes fonts and other terminal settings from your Ghostty
config.

## Limits

- Each app has one window. It has no tabs or splits.
