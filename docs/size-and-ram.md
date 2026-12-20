# Size and RAM

We use these numbers to compare each change in
[swift-libghostty-shell-plan.md](swift-libghostty-shell-plan.md) with the build before it.

How we measure:

- Size: `du -sh` on the `.app`, `stat -f%z` on the binary, `size -m` on the binary.
- RAM: `footprint -p <pid>` 10–15 s after the window opens. The window is 1000 × 700, on an
  Apple M4 with macOS 27.2.1.
- "htop idle" is `apps/htop.toml`. "fish 200k" runs `seq 1 200000; exec fish`, so the
  scrollback holds 200,000 lines.

## Results

| Build | Commit | Bundle | Binary | `__TEXT` | htop idle | fish 200k |
|---|---|---|---|---|---|---|
| GPUI + `gpui-libghostty` 0.4.1 | `07b7d10` | 29 MB | 27.7 MB | 22.6 MB | 145 MB | 147 MB |

## Notes on the baseline

- `Contents/Resources/Licenses` is 1.9 MB. `rust-std.txt` (1.43 MB) and `crates.txt`
  (0.24 MB) are most of it.
- In the htop footprint, 107 MB is graphics memory: `IOSurface` 53 MB, unmapped graphics
  43 MB and `IOAccelerator` 11 MB. `Malloc Small` is 19 MB.
- `libghostty-internal.a` from `mise run ghostty_build` (`ReleaseSmall`, stripped, no custom
  shaders, no JetBrains Mono) is 12.4 MB. The archive from `gpui-libghostty` is 147.6 MB, but
  it keeps debug info, so only the linked app sizes compare.
