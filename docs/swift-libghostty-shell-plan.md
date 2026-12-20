# Plan: Swift/AppKit shell on a size-tuned libghostty

## Context

The goal is a smaller app bundle and less RAM. The app must stay a real Ghostty terminal with fish shell integration and themes.

What we measured in the GPUI build (`dist/Htop AppShell.app`, 29 MB):

- `Contents/MacOS/Htop AppShell` is 27.7 MB. `__text` is 12.9 MB, `__const` is 7.3 MB and `__eh_frame` is 1.2 MB.
- About 6 MB of the code is Rust: GPUI, font-kit, image, the bundler, `toml` and `plist`.
- `gpui-libghostty` 0.4.1 builds the full libghostty (`-Doptimize=ReleaseFast`, no strip, no CPU tuning). This also links glslang and spirv-cross (about 2.6 MB of code, used only for `custom-shader`), the ImGui inspector, and the embedded JetBrains Mono and Nerd Font symbol fonts.
- The 1.9 MB of license text and the 0.39 MB of themes are embedded in the binary with `include_dir!`. The licenses are also copied into `Contents/Resources/Licenses`.
- RAM: `shim/ghostty_surface.m` in the crate adds libghostty's own `NSView` on top of GPUI's Metal view. So each window runs two Metal renderers, two font stacks and two glyph atlases.

Chosen direction (selected in the question prompt): replace GPUI with a small Swift/AppKit shell that links a libghostty that we build ourselves. Keep the Nerd Font symbols and remove JetBrains Mono. The Rust code stays as the build-time bundler only. No Rust ships in the app.

The size budget was a bundle of 12 MB or less. The built bundle is 6.6 MB (see `docs/size-and-ram.md`).

The work is done. Pull request #3 merged the branch `swift-libghostty-shell`.

## 0. Baseline

Before any change, record the numbers for comparison:

- `du -sh`, `size -m` and `stat -f%z` on the GPUI app binary.
- RAM: open `Htop AppShell` at 1000 × 700, wait 10 s, run `footprint -p <pid>` and `vmmap --summary <pid>`. Do this again after `seq 1 200000` in a fish app.
- Write the numbers to `docs/size-and-ram.md`. Later steps add rows to this file.

## 1. Build libghostty ourselves

New files:

- `ghostty/pin.json`: the Ghostty commit, tarball URL and sha256. Use the same pin as `gpui-libghostty` 0.4.1 (1.4.0, `83fb95624b0439ee660c2679b43b38c8b63769cd`). We know this pin builds on this Mac with only the Command Line Tools.
- `ghostty/patches/` with a `series` file. Copy these macOS patches from `gpui-libghostty-0.4.1/patches/ghostty/` (MIT. Add their notice as `licenses/native/gpui-libghostty.txt`):
  - `build.zig.patch` installs `libghostty-internal.a` on macOS without an xcframework.
  - `pkg/apple-sdk/build.zig.patch` uses `SDKROOT`.
  - `src/build/SharedDeps.zig.patch` and `src/renderer/metal/shaders.zig.patch` compile the Metal shaders at run time. These patches are necessary because the Command Line Tools have no `metal` compiler (`xcrun -f metal` fails here).
  - `src/font/embedded.zig.patch` and `src/font/SharedGridSet.zig.patch` remove the test fonts and Noto emoji, and use the system emoji fonts.
  - `src/termio/Exec.zig.patch` adds `GHOSTTY_QUIET_LOGIN`.
  - Do not copy the OpenGL, Wayland, `embedded.zig` host-context and `ghostty.h` patches. Check each copied patch for a dependency on one of these.
- New patches of our own:
  - `no-custom-shaders.patch`: change `src/renderer/shadertoy.zig` so that it loads no shaders. Remove the glslang start-up from `src/global.zig`. Remove the glslang and spirv-cross dependencies from `src/build/SharedDeps.zig`. This also removes their global constructors, which would otherwise keep their code alive after `-dead_strip`.
  - `menlo-backup-font.patch`: keep `symbols_nerd_font` and remove the JetBrains Mono faces from `src/font/embedded.zig`. Make `Menlo` the backup font in `src/font/SharedGridSet.zig`.
  - `install-resources.patch`: install terminfo and shell integration in a macOS library build too.
- `scripts/ghostty-build.sh` and the mise task `ghostty_build`. The script does these steps:
  1. Download the tarball and check its sha256.
  2. Apply the patches in `series` with `patch -p1`.
  3. Run `zig build` with the same environment as `NativeTools` in the crate's `build.rs`: `DEVELOPER_DIR`, `SDKROOT`, `CC`/`AR`/`LD` from the toolchain, and the Command Line Tools first in `PATH`.
  4. Put the output in `build/ghostty/`. Skip the build when the hash of the pin and the patches has not changed.

Zig flags (the crate's flags, with these changes):

```
-Dapp-runtime=none -Demit-xcframework=false -Demit-macos-app=false -Demit-docs=false
-Demit-bench=false -Demit-webdata=false -Demit-themes=false -Di18n=false -Dsentry=false -Dversion-string=1.4.0
-Dtarget=aarch64-macos.13.0 -Dcpu=apple_m1 -Doptimize=ReleaseSmall -Dstrip=true -Demit-terminfo=true
```

- We use `-Dcpu=apple_m1` because an app built for `apple_m4` does not run on M1–M3 Macs. The size gain from `apple_m4` is small. Check the CPU names with `zig targets`.
- `-Demit-terminfo=true` gives `share/terminfo/78/xterm-ghostty`. The `share/ghostty/shell-integration/fish/` folder also comes from this build.
- SIMD stays on, so the parser stays fast.

Check: `nm build/ghostty/lib/libghostty-internal.a | grep -ci glslang` gives 0. Record the size of the archive.

## 2. Swift package for the app

With Swift 6.4.2 from the Command Line Tools, SwiftPM is enough. We do not need an Xcode project.

- `Package.swift`: one executable target, `AppShell`, for macOS 13 on arm64.
  - The C module `CGhostty` contains `module.modulemap` and points at `build/ghostty/include/ghostty.h`.
  - Linker settings: `-L build/ghostty/lib -lghostty-internal -lc++ -lobjc`, and the frameworks from the crate's `build.rs`: AppKit, Carbon, CoreFoundation, CoreGraphics, CoreText, CoreVideo, Foundation, IOSurface, Metal and QuartzCore.
  - Size flags: `-Osize`, `-Xlinker -dead_strip` and `-Xlinker -dead_strip_dylibs`.
- `mise run app_build` runs `swift build -c release --arch arm64`. The bundler runs `strip -x` on its copy of the product. The Swift runtime is part of macOS, so the app does not contain it.

Files in `Sources/AppShell/`:

| File | Job |
|---|---|
| `main.swift` | Starts `NSApplication`. Sets up the menus: the app menu (About, Hide, Quit), View > Switch Theme… (⇧⌘T) and Window > Close. Uses the same key bindings as `src/shell.rs`. About calls `orderFrontStandardAboutPanel`, which shows `Resources/Credits.rtf` with no code of ours. When `APPSHELL_SCREEN` is set, the window opens on the `NSScreen` with that `localizedName`. Tests use it to put the window on the DeskPad display. |
| `Ghostty.swift` | Owns `ghostty_app_t` and `ghostty_config_t`. Runtime callbacks: `wakeup` calls `ghostty_app_tick` on the main queue, `action`, clipboard read/write through `NSPasteboard` (plain text, as the crate does), and `close_surface`, which quits the app. |
| `TerminalView.swift` | An `NSView` that holds one `ghostty_surface_t`. Handles keys (`ghostty_surface_key` and `NSTextInputClient` for IME), mouse buttons, mouse position and scroll, focus, size and backing scale. Use `shim/ghostty_surface.m` in the crate (500 lines) as the list of calls that the app must make. Use Ghostty's `macos/Sources/Ghostty/SurfaceView_AppKit.swift` for the key and IME details. |
| `AppConfig.swift` | Reads the `UserkeyAppShell` dictionary from `Bundle.main.infoDictionary`: the command line, cwd, the `PATH` entries, width, height, theme and shell integration. The name and bundle ID come from the standard keys. The app parses no TOML. |
| `Themes.swift` | Reads `Resources/themes.deflate` (described below) with `NSData.decompressed(using: .zlib)`. Lists the theme names together with `~/.config/ghostty/themes`. Resolves a name to a path, which is the `theme` value for the config override. |
| `ThemePicker.swift` | A side panel with an `NSSearchField` and an `NSTableView`. It works like `src/picker.rs`: type to filter, the arrow keys preview a theme, Return keeps it, Esc cancels, and "Default" removes the choice. |
| `Saved.swift` | Reads and writes `theme = "…"` in `~/.config/userkey-app-shell/<bundle_id>.toml`, so that themes saved by the GPUI app still load. |

Config and themes:

- At start, the app runs `ghostty_config_new`, then `ghostty_config_load_default_files` and `ghostty_config_load_recursive_files` (the user's font and other settings), then `ghostty_config_load_file(<override>)`, then `ghostty_config_finalize`. `<override>` is `~/Library/Caches/<bundle_id>/ghostty.conf`.
- The override sets `theme = …` from the first of these that is set: the saved theme, the app's `theme`, then `theme` in the user's Ghostty config. This is the order that the GPUI app used.
- To resolve a theme name:
  - An absolute path is used as is.
  - A file in `~/.config/ghostty/themes` is passed by name.
  - Otherwise, the app writes the theme text from the blob to `~/Library/Caches/<bundle_id>/themes/<name>` and passes that path.
- `light:X,dark:Y` goes to Ghostty as `light:<path>,dark:<path>`. When the window appearance changes, the app calls `ghostty_surface_set_color_scheme`. Ghostty then applies the full theme, including the cursor and selection colors. This removes the first item in "Limits" in the README.
- A theme change (picker preview or keep) writes the override again and calls `ghostty_surface_update_config` with a new finalized config.
- Fish: when the command's program is `fish`, the override sets `shell-integration = fish`. Ghostty then sets `XDG_DATA_DIRS` for the child process, and this still works through the `/bin/sh` wrapper. Ghostty finds its resources through the sentinel file `Contents/Resources/terminfo/78/xterm-ghostty`, and then uses `Contents/Resources/ghostty` (see `src/os/resourcesdir.zig`).
- The surface gets `command`, `working_directory` and `env_vars` (`PATH`) through `ghostty_surface_config_s`. Set `GHOSTTY_QUIET_LOGIN` in `env_vars`.
- We do not use the `wait_after_command` of the surface. The shell wrapper in `command_line()` keeps the window open, because it also does this after a failed command.

## 3. Rust becomes the bundler only

The CLI: `bundle <app.toml> [--install] [--personal]`, `run <app.toml>`, `themes`. Only `--personal` is new.

- `Cargo.toml`: remove `gpui`, `gpui_platform` and `gpui-libghostty`. Add `flate2` to write the themes blob.
- Delete `src/shell.rs` and `src/picker.rs`.
- `src/theme.rs`: keep the name checks, the `light:`/`dark:` parsing and the list of names. Remove the color parsing, because Ghostty reads the theme files now. Keep the test that every built-in theme sets all 18 colors.
- `src/config.rs`: keep the parsing and the checks. `command_line()` now writes the wrapper command without `/usr/bin/env PATH=…`, because `PATH` goes through `env_vars`.
- `src/bundle.rs` writes these files:
  - `Contents/MacOS/<name>` is a copy of the Swift product (`.build/out/Products/Release/AppShell`, or `.build/arm64-apple-macosx/release/AppShell` from an older SwiftPM). It is not a copy of `current_exe()`. If the product is missing, the bundler stops with the message "run `mise run app_build`".
  - `Info.plist` with the `UserkeyAppShell` dictionary. `[plist]` cannot set this key, as it already cannot set `CFBundleIdentifier`.
  - `Resources/themes.deflate`: a JSON object of name to text, compressed as raw DEFLATE.
  - `Resources/terminfo/78/xterm-ghostty` and `Resources/ghostty/shell-integration/fish/**`. These are the only resources that we copy from `build/ghostty/share`.
  - `Resources/Credits.rtf`, a copy of `licenses/Credits.rtf` (see step 4). It replaces the `Resources/Licenses` folder.
  - `AppIcon.icns`, as now. Stop copying `app.toml` into the bundle.
- `--personal` is for an app that never leaves this Mac. The license conditions of the third-party code apply only when the app goes to another person, so the bundler leaves out `Credits.rtf`. It sets `Personal = true` in the `UserkeyAppShell` dictionary, which `bundle_check` reads. The About panel shows no credits, because the file is not there.
- `run` builds the bundle in `target/run/` and starts its executable directly, so stderr shows in the terminal.
- mise task `bundle` depends on `ghostty_build` and `app_build`, then runs `cargo run --release -- bundle`.
- Add `apps/fish.toml` with `command = "fish"` as the fish example.

## 4. Licenses and checks

- `licenses/native.json`: remove glslang, spirv-cross and jetbrains-mono. Add gpui-libghostty (the patches). Find out what the archive really links with `nm`. For example, check whether FreeType is still linked when the font backend is CoreText.
- `scripts/licenses.sh`: stop writing `crates.txt` and `rust-std.txt` (1.67 MB together), because no Rust ships in the app.
- `scripts/licenses.sh` also writes `licenses/Credits.rtf` with `textutil -convert rtf`. It has no introduction: first a bullet list of each part with its license, then each license text under a heading. The parts are `LICENSE` (this app), `themes/LICENSE` and each entry of `licenses/native.json`. A `notice` in `native.json` adds a line that a license requires, such as the FreeType credit or the z2d source link.
  The remaining license text is about 150 KB. Commit `Credits.rtf`, so that a bundle needs no network.
- `scripts/bundle-check.sh`:
  - Replace the `Licenses` folder check: `Contents/Resources/Credits.rtf` must be the same as `licenses/Credits.rtf`.
  - If the app has `Personal = true`, fail with "this app was built with --personal; build it again without --personal to share it".
  - Keep the libintl and home-folder checks. Add a check that `nm` finds 0 glslang or spirv symbols. Add a size line for the binary and the bundle.

## 5. README

Update these parts:

- The summary: AppKit draws the window and libghostty draws the terminal.
- The install list: Swift comes with the Command Line Tools.
- The build commands: `mise run bundle apps/htop.toml --install`.
- "Themes": add the full color support.
- "Limits": remove the cursor and selection limit.
- "Share an app": the app no longer contains the TOML file. It does contain the command in `Info.plist`. The credits are in About, not in a Licenses menu item. An app built with `--personal` must not be shared.
- "Licenses": `licenses/Credits.rtf` is the file that goes into each app. `mise run licenses` writes it again.

## Verification

Test windows never open on the developer's monitors. They open on a DeskPad virtual display (`brew install --cask deskpad`):

- Start DeskPad hidden with `open -g -j -a DeskPad`. Quit it when the checks are done.
- Set the DeskPad display to 1920 × 1080 at scale 2, as the developer's monitor, with `CGConfigureDisplayWithDisplayMode` and `.forSession`. At scale 1 the RAM numbers are too low to compare.
- Start each test app with `open -g -n --env "APPSHELL_SCREEN=DeskPad Display"`. With `APPSHELL_SCREEN` set, the app is an accessory app and does not take focus.
- See the window with `screencapture -x -D <display number>`.
- Measure RAM with `footprint -p <pid>`. The real GPU draws the DeskPad display, so these numbers compare with the baseline.

1. `mise run ghostty_build`. The archive exists, and `nm` finds 0 glslang or spirv symbols.
2. `mise run app_build`, then `cargo test` for the bundler tests:
   - The plist test also checks the `UserkeyAppShell` dictionary, `Credits.rtf` and the `ghostty` resource files.
   - A new test builds with `--personal`. It checks that there is no `Credits.rtf` and that `Personal` is `true`.
3. `mise run bundle apps/htop.toml --install`, then open the app from Finder. htop draws, keys and the mouse work, ⌘Q, ⌘H and ⌘W work, and the app quits when htop exits.
4. `apps/fish.toml`:
   - `echo $TERM` gives `xterm-ghostty`.
   - `echo $GHOSTTY_SHELL_FEATURES` is set.
   - `infocmp xterm-ghostty` works in the app.
   - Nerd glyphs show in the prompt.
   - IME input works (for example, Japanese kana).
   - Copy and paste works.
5. Themes:
   - ⇧⌘T: preview with the arrow keys, Return keeps the theme after a restart, Esc goes back.
   - A `light:…,dark:…` theme follows the system appearance switch.
   - The cursor and selection colors come from the theme.
   - A theme in `~/.config/ghostty/themes` shows in the list and wins over a built-in theme of the same name.
6. `mise run bundle_check "dist/Htop AppShell.app"` passes, and About shows the credits. A `--personal` build of the same app fails `bundle_check` with the `--personal` message.
7. Compare size and RAM with step 0 in `docs/size-and-ram.md`. Time `cat` of a 50 MB file in the app with ReleaseSmall and with ReleaseFast. If ReleaseSmall is clearly slower, record the trade-off and let the developer choose.
