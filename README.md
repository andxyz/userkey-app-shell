# userkey-app-shell

![A terminal builds Htop AppShell from a TOML file and opens it. htop starts in its own window.](docs/demo.webp)

## Summary

Run a terminal program as its own macOS app. Each app has its own name,
Dock icon and theme. Typically, I would personally bind the app to a custom superkey/userkey shortcut key sequence. 

[GPUI](https://gpui.rs) draws the window and [libghostty](https://ghostty.org) draws the
terminal. You do not need Ghostty.app.

All apps use the same binary. A small TOML file sets the program to run and the name of
the app.

## Build Htop AppShell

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
`dist/Htop AppShell.app`, and `--install` copies it to `~/Applications`. The first build
takes a few minutes because it compiles libghostty.

## Make another app

1. Copy `apps/htop.toml` to a new file.
2. Change the values:

   ```toml
   name = "Lazygit" # lazygit is an awful example, lol
   bundle_id = "local.userkey-app-shell.lazygit"
   command = "lazygit"
   path = ["/opt/homebrew/bin"]
   cwd = "~/code"
   theme = "Dracula"
   ```

3. Run `bundle` on the new file.

| Key | Meaning |
|---|---|
| `name` | The name in the Dock, the menu bar and Finder, without the postfix. `Htop` becomes `Htop AppShell`. Required |
| `bundle_id` | A unique ID for the app. Required |
| `command` | The command to run. `/bin/sh` runs it, so arguments and `~` work. Required |
| `path` | Directories to add to `PATH`. Finder does not give an app the `PATH` of your shell |
| `cwd` | The starting directory. Default `~` |
| `theme` | A Ghostty theme, or `light:X,dark:Y` to follow the system |
| `icon` | A `.png` or `.icns` file, relative to the TOML file. A 1024 × 1024 `.png` works best |
| `version` | Default `1.0.0` |
| `width`, `height` | The window size. Default 1000 × 700 |
| `wait_after_command` | If `true`, the window stays open after the program exits, until you press Return. Default `false` |
| `[plist]` | Other `Info.plist` keys. They replace generated keys of the same name |

To try a file without a bundle, use `run`:

```sh
mise exec -- cargo run --release -- run apps/htop.toml
```

When the program exits, the app quits. If the program fails, the window stays open and
shows the error. To keep the window open after each exit, set `wait_after_command = true`.

## Themes

All of Ghostty's themes are built in. This command lists them:

```sh
mise exec -- cargo run --release -- themes
```

To change the theme in an app, select **View > Switch Theme…** or press Cmd-Shift-T. A panel
opens:

- Type to filter the list.
- Press the arrow keys to preview a theme.
- Press Return to keep the theme, or Esc to cancel.
- Select "Default" to remove your choice.

The app uses the first of these that is set:

1. The theme that you kept in the panel. The app saves it in
   `~/.config/userkey-app-shell/<bundle_id>.toml`.
2. `theme` in the TOML file of the app
3. `theme` in your Ghostty config
4. Ghostty's default colors

To add a theme, put a Ghostty theme file in `~/.config/ghostty/themes/`. The app also takes
fonts and other terminal settings from your Ghostty config.

## Share an app

Each app contains the licenses of everything inside it, in `Contents/Resources/Licenses`. To
see them, select **Licenses** in the app menu.

Before you share an app, check it:

```sh
mise run bundle_check "dist/Htop AppShell.app"
```

Then make sure of these points:

- `bundle` signs the app only for the Mac that built it. Other Macs block the app until you
  sign it with a Developer ID and notarize it.
- The app contains its TOML file, so other people can read your `command`, `path` and `cwd`.
- You need the right to share your `icon`. If its license requires a notice, `bundle` does not
  add it for you.
- The app does not contain the program that it runs. Other people must install that program.

## Limits

- The app does not use the cursor and selection colors of a theme. `gpui-libghostty` accepts
  only the background, the foreground and the 16 palette colors.
- Each app has one window. It has no tabs or splits.

## Licenses

userkey-app-shell uses the MIT license. The text is in `LICENSE`. This also covers the icon
`apps/htop.png`, which was made for this repo.

The files in `themes/ghostty` come from
[iTerm2-Color-Schemes](https://github.com/mbadolato/iTerm2-Color-Schemes). Their license is
in `themes/LICENSE`.

`licenses` has the licenses of the other software in an app: the Rust crates, the Rust
standard library, Ghostty, its native libraries and its fonts.

After you change a dependency, write these files again and check them:

```sh
mise run licenses
mise run licenses_check
```

If `licenses_check` reports a new version of Ghostty, update `licenses/native.json` first.
