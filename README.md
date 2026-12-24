# userkey-app-shell

![Htop AppShell: htop runs in its own macOS window.](docs/demo.jpg)

![A terminal builds Htop AppShell from a TOML file and opens it. htop starts in its own window. The build is sped up 40 times.](docs/demo.webp)

## Summary

Run a terminal program as its own macOS app. Each app has its own name,
Dock icon and theme. Typically, I would personally bind the app to a custom superkey/userkey shortcut key sequence. 

A small AppKit app holds the window, and [libghostty](https://ghostty.org) draws the
terminal. You do not need Ghostty.app. An app is about 6.5 MB.

All apps use the same binary. A small TOML file sets the program to run and the name of
the app.

## Build Htop AppShell

Install these first:

- [mise](https://mise.jdx.dev)
- the Xcode Command Line Tools, which include Swift
- htop (`brew install htop`)

Then run:

```sh
mise install
mise run bundle apps/htop.toml --install
```

`mise install` gets the versions of Rust and Zig that this repo uses. `bundle` writes
`dist/Htop AppShell.app`, and `--install` copies it to `~/Applications`. The first build
takes a few minutes because it compiles libghostty (`mise run ghostty_build`) and the
Swift app (`mise run app_build`).

`apps/fish.toml` makes a fish app with Ghostty's fish shell integration.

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

To try a file, use `run`. It builds the app in `target/run` and shows its messages in your
terminal:

```sh
mise exec -- cargo run --release -- run apps/htop.toml
```

When the program exits, the app quits. If the program fails, the window stays open and
shows the error. To keep the window open after each exit, set `wait_after_command = true`.

## Themes

All of Ghostty's themes are built in. The app applies all the colors of a theme, also the
cursor and selection colors. This command lists the themes:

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
fonts and other terminal settings from your Ghostty config. If your config sets no font, the
app uses Menlo. `custom-shader` has no effect in these apps.

## Share an app

Each app contains the licenses of everything inside it, in `Contents/Resources/Credits.rtf`.
To see them, select **About** in the app menu.

If an app never leaves your Mac, you can leave out the credits:

```sh
mise run bundle apps/htop.toml --personal
```

Do not share an app that you built with `--personal`. Before you share an app, check it:

```sh
mise run bundle_check "dist/Htop AppShell.app"
```

Then make sure of these points:

- `bundle` signs the app only for the Mac that built it. Other Macs block the app until you
  sign it with a Developer ID and notarize it.
- The `Info.plist` of the app contains your `command`, `path` and `cwd`, so other people can
  read them.
- You need the right to share your `icon`. If its license requires a notice, `bundle` does not
  add it for you.
- The app does not contain the program that it runs. Other people must install that program.

## Limits

- Each app has one window. It has no tabs or splits.

## Licenses

userkey-app-shell uses the MIT license. The text is in `LICENSE`. This also covers the icons
`apps/htop.png` and `apps/spotify-art.png`, which were made for this repo. `apps/fish.png` uses
the fish logo of the fish-shell project. `licenses/native.json` gives its source.

The files in `themes/ghostty` come from
[iTerm2-Color-Schemes](https://github.com/mbadolato/iTerm2-Color-Schemes). Their license is
in `themes/LICENSE`.

`licenses` has the licenses of the other software in an app: Ghostty, its native libraries
and the Nerd Font symbols. `mise run licenses` joins them into `licenses/Credits.rtf`, the
file that goes into each app. The Rust code in this repo only builds the apps, so no Rust
code is in an app.

Our Ghostty build changes Ghostty with the patches in `ghostty/patches`. Their README
says what each patch does.

After you change a dependency, write these files again and check them:

```sh
mise run licenses
mise run licenses_check
```

If `licenses_check` reports a new version of Ghostty, update `licenses/native.json` first.
