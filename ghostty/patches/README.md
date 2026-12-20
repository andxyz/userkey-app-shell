# Ghostty patches

`scripts/ghostty-build.sh` applies these patches, in the order of `series`, to the Ghostty
source in `../pin.json`. A patch that does not apply exactly stops the build.

## From gpui-libghostty

These files come from [gpui-libghostty](https://github.com/behzade/gpui-libghostty) 0.4.1
(MIT) without changes:

| Patch | What it does |
|---|---|
| `build.zig.patch` | Installs `lib/libghostty-internal.a` on macOS, without an XCFramework |
| `pkg/apple-sdk/build.zig.patch` | Uses `SDKROOT` for the macOS headers |
| `src/build/SharedDeps.zig.patch`, `src/renderer/metal/shaders.zig.patch` | Compiles the Metal shaders when the app starts, so the Command Line Tools are enough to build |
| `src/font/embedded.zig.patch`, `src/font/SharedGridSet.zig.patch` | Removes the test fonts and Noto emoji. Uses Apple Color Emoji |
| `src/termio/Exec.zig.patch` | Adds `GHOSTTY_QUIET_LOGIN`, which hides the "Last login" line |

## Our patches

| Patch | What it does |
|---|---|
| `no-custom-shaders.patch` | Removes glslang and spirv-cross. A `custom-shader` setting writes a warning and has no effect |
| `menlo-backup-font.patch` | Removes JetBrains Mono. Menlo from the system is the backup font. The Nerd Font symbols stay |
| `install-resources.patch` | Installs terminfo and shell integration in a macOS library build too |

## Change a patch

1. Run `scripts/ghostty-build.sh --source-only`. It writes the patched source to
   `build/ghostty-src`.
2. Make a second copy without your patch, change the source, and write the patch again with
   `diff -u`. Use `a/` and `b/` paths.
3. Run `mise run ghostty_build`.
