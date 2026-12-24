# Record the README demo

The README shows two files:

- `docs/demo.jpg`: a still of the booted `Htop AppShell` window.
- `docs/demo.webp`: a short animation. A terminal types `mise run bundle apps/htop.toml`, the build runs (fast-forwarded),
  then `open "dist/Htop AppShell.app"` boots htop in its own window.

The animation is an animated WebP. GitHub removes `autoplay` and `loop` from a `<video>` in a README. A GIF also plays by
itself, but it is about three times as large.

## Tools

- DeskPad (`brew install --cask deskpad`). It adds a virtual display, so the demo windows do not open on your monitors
  and do not take focus.
- ffmpeg: `mise exec conda:ffmpeg@9.1.0 -- ffmpeg`. Do not add it to `mise.toml`.
- A built `target/release/userkey-app-shell` and `.build/release/AppShell` in the main checkout, for the typing terminal.

## Steps

Put all scratch files in one folder, `$S`.

1. **Clean clone.** Make a sparse disk and clone the repo on it, so the build starts cold:

   ```sh
   hdiutil create -size 8g -type SPARSE -fs APFS -volname demo $S/demo.sparseimage
   hdiutil attach -nobrowse $S/demo.sparseimage
   git clone -q <repo> /Volumes/demo/userkey-app-shell
   mise trust /Volumes/demo/userkey-app-shell/mise.toml
   ```

2. **DeskPad.** Start it hidden with `open -g -j -a DeskPad`. Its display is 1920 × 1080 at scale 2. Find its ffmpeg
   device number with `ffmpeg -f avfoundation -list_devices true -i ""` (a "Capture screen N" entry). With two
   monitors, DeskPad was "Capture screen 2", device `4`.

3. **Typing terminal.** `$S/demo.sh` waits for the file `$S/go`. Then it types each command one character at a time
   and runs it:

   - `mise run bundle apps/htop.toml`
   - `open "dist/Htop AppShell.app"`. It really runs `open -n --env "APPSHELL_SCREEN=DeskPad Display" ...`.

   `$S/terminal.toml` runs `bash $S/demo.sh` with `cwd = "/Volumes/demo"`, 960 × 560. Start it from the main checkout:

   ```sh
   APPSHELL_SCREEN="DeskPad Display" target/release/userkey-app-shell run $S/terminal.toml &
   ```

4. **Place the windows.** A small Swift tool sets the window position and size with the Accessibility API
   (`AXUIElementSetAttributeValue` on `kAXPositionAttribute` and `kAXSizeAttribute`). Global coordinates on the DeskPad
   display:

   | Window | Position | Size |
   |---|---|---|
   | Terminal AppShell | 2310, 185 | 960 × 560 |
   | Htop AppShell | 2450, 300 | 960 × 600 |

   The demo area is 1200 × 780 points at 2280, 150. In the 3840 × 2160 recording that is `crop=2400:1560:720:300`.

5. **Record.** Use ffmpeg, not `screencapture -v`. `screencapture` drops the file when you stop it early, and the build
   time is not known before.

   ```sh
   mkfifo $S/ctl
   ffmpeg -f avfoundation -capture_cursor 0 -framerate 30 -i "<N>:none" \
     -c:v h264_videotoolbox -b:v 20M $S/rec.mov < $S/ctl &
   exec 3>$S/ctl
   touch $S/go
   # wait for the Htop AppShell process, place its window, wait about 14 s
   printf q >&3; exec 3>&-
   ```

   `demo.sh` writes the times of `build_start`, `build_end` and `open` to `$S/times`. Use them for the cut points.

6. **Check frames.** Make contact sheets (`fps=1,scale=500:-1,tile=4x7`) of the start, the build and the boot. Look at
   them before you encode.

7. **Cut and encode.** Typing at about 1.2×, the build fast-forwarded to a few seconds, the boot at real speed until htop
   has drawn:

   ```sh
   CUT="[0:v]crop=2400:1560:720:300,fps=30,split=3[x][y][z];\
   [x]trim=T0:T1,setpts=(PTS-STARTPTS)/1.2[a];\
   [y]trim=T1:T2,setpts=(PTS-STARTPTS)/SPEED[b];\
   [z]trim=T2:T3,setpts=PTS-STARTPTS[c];[a][b][c]concat=n=3:v=1"
   ffmpeg -i rec.mov -filter_complex "$CUT,fps=10,scale=1000:-2:flags=lanczos" \
     -c:v libwebp_anim -lossless 0 -q:v 60 -compression_level 6 -loop 0 docs/demo.webp
   ```

   Set `SPEED` so that the build takes about 4 s. Keep `docs/demo.webp` at 1.2 MB or less. Animated WebP does not
   decode in ffmpeg. To check frames and loop count, read the file with ImageIO (`CGImageSourceCreateWithURL`).

   The December 2026 take used these values. The cold build took 154 s.

   | Value | Used |
   |---|---|
   | `T0`, `T1`, `T2`, `T3` | 1.5, 4.6, 158.2, 171 |
   | `SPEED` | 40 |
   | WebP quality | `-q:v 70`: 663 KB, 19.2 s. `-q:v 80` was 1.35 MB |

8. **Still.** Take one frame of the booted htop window, cropped to the window, about 1000 px wide:
   `ffmpeg -ss <t> -i rec.mov -frames:v 1 -vf "crop=...,scale=1000:-1" -q:v 3 docs/demo.jpg`.

9. **Keep the originals** in `~/Downloads`: `htop-appshell-demo-full.mov` (raw) and `htop-appshell-demo.mp4`
   (the same cut, `libx264 -crf 22`, 1600 px wide).

10. **Clean up.** Close the demo apps, quit DeskPad, `hdiutil detach /Volumes/demo`, and delete `$S`.

## Check

- The WebP loops, and its text is readable at full size.
- The README shows the still above the animation. Check it on GitHub after the push.
