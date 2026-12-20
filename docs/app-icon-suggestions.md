# App icon suggestions

These notes help you make an icon that matches `apps/htop.png`, `apps/fish.png` and
`apps/spotify-art.png`. Set the icon with `icon = "<file>.png"` in the TOML file of the app.

## Size and shape

| Part | Value |
|---|---|
| Canvas | 1024 × 1024 px PNG with alpha |
| Tile | A rounded square from 100 to 924 px on each axis (824 × 824 px) |
| Corner radius | About 185 px |
| Outside the tile | Fully transparent |
| Art area | About 170 to 850 px. Keep the art away from the corners of the tile |

The PNG contains the tile shape and the transparent margin itself, as `apps/htop.png` does. The
100 px margin makes the icon about the same size as other icons in the Dock. Newer macOS
versions can show icons differently, so check the icon in the Dock on the macOS that you use.

## Colors

The tile background is a vertical gradient:

| Position | Color |
|---|---|
| Top (y = 100) | `#2b303b` |
| Middle | `#21252e` |
| Bottom (y = 924) | `#171a21` |

The art uses colors close to One Half Dark:

| Name | Color | Used in |
|---|---|---|
| Green | `#8cc570` | htop bars |
| Yellow | `#e5c07b` | htop bars, sun, record label |
| Red | `#e0616b` | htop bars |
| Dark gray | `#3a404d` | empty part of the htop bars |
| Orange | `#d19a66` | record label |
| Pink | `#e06c75` | sunset bands |
| Purple | `#c678dd` | album sleeve |
| Logo green | `#4abc39` | fish logo, from its SVG |
| Logo blue | `#5ba7e0` | the `3` of the fish logo, from its SVG |

These values come from the raw bytes of the PNG files. Do not read colors with
`NSBitmapImageRep.colorAt(x:y:)` and `usingColorSpace(.sRGB)`: on this Mac, that showed every
color about 13 levels too light, and the first two icons got a tile that was too light. Read
the bytes from `CGImage.dataProvider` instead.

## Art tips

- Use one large, simple shape that fills about 60–70% of the tile width. At 16 px, small
  details disappear: the record grooves cannot be seen, and neither could the bubbles of the
  first fish icon.
  The big shapes and the color blocks stay clear.
- Use large flat areas of color with strong contrast against the dark tile. The htop bars stay
  readable at 16 px because each bar is a solid block of color.
- A soft shadow (blur about 30 px, black at 45–55%) separates two shapes that overlap, for
  example the album sleeve and the record.
- Thin lines get faint at small sizes. The fish logo is made of thin strokes: it reads at
  32 px, but it is faint at 16 px. A wide logo also gets small: the fish logo is 712 × 451,
  so at 660 px wide it fills only about half of the tile height.
- Show what the app does. Do not use the logo, colors or name of a company. For example, the
  spotify-art icon shows a record and an album sleeve, not the Spotify logo.
- You can use the logo of an open-source project when its license lets you, as the fish icon
  does. Add it to `licenses/native.json` with its license text, or with a `notice` that gives
  its source, so that `Credits.rtf` lists it.
- If the license of the art requires a notice, `bundle` does not add it for you.

To draw an SVG, load it with `NSImage(contentsOfFile:)`. Draw it into the icon context through
`NSGraphicsContext(cgContext:flipped:)`. The fish icon uses the whole SVG, scaled to 660 px
wide and centered on the tile.

If you use only part of an SVG, look at the whole art before you cut it. In the fish logo,
the `><` after the body is the tail of the fish, and its `<` is also the start of `<3`. A cut
before that `<` takes off the tail. It is safer to delete whole `<path>` elements than to clip
at a position.

## File size

`bundle` makes `AppIcon.icns` from the PNG with `sips` and `iconutil`. The `.icns` holds 10
PNG files: 16, 32, 128, 256 and 512 px, each at 1x and 2x. It is part of the size of the
bundle.

| Icon | `AppIcon.icns` |
|---|---|
| htop (flat bars) | 193 KB |
| fish (thin lines of the fish logo) | 382 KB |
| spotify-art (gradients and shadows) | 546 KB |

The first fish icon, with gradients on the fish, was 424 KB. Gradients and soft shadows make
the file larger. If size matters more than looks, use flat colors.

## Make and check an icon

The icons were drawn with CoreGraphics in short Swift programs. CoreGraphics puts the
origin at the bottom left. To draw with the origin at the top left, flip the context first:

```swift
context.translateBy(x: 0, y: 1024)
context.scaleBy(x: 1, y: -1)
```

Clip to the tile path, draw the background gradient, and then draw the art. Write the image
with `CGImageDestination` as a PNG.

To check an icon:

1. Look at it at small sizes: `sips -z 32 32 icon.png --out icon-32.png`. Do this for 16, 32
   and 64 px.
2. Put it next to `apps/htop.png` at the same size, and compare the margin, the corners and
   the colors.
3. Build the app with `mise run bundle <app.toml>`, and look at the icon in Finder and in the
   Dock.
