# Rust/WASM Cross-Stitch Module

A Rust library, compiled to WebAssembly, that turns a photo or a graphic into a cross-stitch pattern: a grid of stitches, each assigned to a DMC thread, plus a legend with thread codes and stitch counts. All processing runs in the browser; images are never sent to a server.

## How it works

```
image (bytes)
  -> resize to (width x k) x (height x k) working pixels, k = 8
  -> stitch grid: average of each k x k block
  -> palette of N colors (imagequant)
       Photo:   palette from the stitch grid
       Graphic: palette from the working image
  -> minority colors: small, saturated, poorly represented groups of
     stitches replace the least needed palette colors (up to 4)
  -> assign colors (nearest palette color in Oklab, no dithering)
       Photo:   each stitch of the grid
       Graphic: each working pixel, then the most frequent color per block
  -> map palette colors to DMC threads (Oklab; clearly different colors
     do not share a thread)
  -> isolated-stitch filter: a stitch with no same-colored edge neighbour
     is replaced only by a similar color, so text and thin lines survive
  -> pattern: grid of legend indices + legend
```

### Pattern styles

| Style | How a block becomes a stitch | Best for |
|---|---|---|
| `PatternStyle.Photo` | average of the block | photos, gradients, small patterns; keeps very thin details |
| `PatternStyle.Graphic` | most frequent palette color in the block | logos, text, flat graphics at larger sizes; crisp colors and far fewer threads, but details thinner than about half a stitch disappear |

Colors are compared in the Oklab color space, where distance matches perceived difference.

## Layout

| Path | Purpose |
|---|---|
| `src/processing/image_io.rs` | pattern size in stitches or cm, resizing |
| `src/processing/aggregation.rs` | block average, block vote, `stitch_grid`, `PatternStyle` |
| `src/processing/color_reduction.rs` | palette, minority colors, color assignment |
| `src/processing/dmc.rs` | Oklab conversion, mapping to DMC threads |
| `src/processing/majority_filter.rs` | isolated-stitch filter |
| `src/wasm_bridge.rs` | `generate_pattern` exported to JavaScript (`wasm32` only) |
| `src/main.rs` | command-line runner for experiments; uses the same pipeline as the browser |
| `dmc_palette.csv` | DMC palette, embedded into the `.wasm` at compile time |

## Quick start

Requirements: Rust 1.85 or newer (edition 2024), the `wasm32-unknown-unknown` target and `wasm-pack`.

```sh
rustup target add wasm32-unknown-unknown
cargo install wasm-pack

wasm-pack build --target web
```

The build produces `pkg/` with `prototype.js` and `prototype_bg.wasm`. A page using the module must be served over HTTP (for example `python3 -m http.server 8000`); opening the file directly does not work.

Tests: `cargo test --lib`.

### Command-line runner

```sh
cargo run --release -- <image in test_images/> <width in stitches> [colors=30] [zdjecie|grafika]
```

Writes two previews (one pixel per stitch) to `test_images/processed_images/`: `<name>.png` (what the browser gets) and `<name>_bez_filtra.png` (before the isolated-stitch filter). Open them with nearest-neighbour scaling.

## JavaScript API

```js
import init, { generate_pattern, PatternStyle } from './pkg/prototype.js';
await init();

const pattern = generate_pattern(
  imageBytes,          // Uint8Array, a PNG or JPEG file
  true,                // unit_is_cm: true = centimeters, false = stitches
  20,                  // width in the chosen unit
  0,                   // height in the chosen unit, 0 = from the image proportions
  14,                  // density_per_inch (canvas count), used only for centimeters
  30,                  // number of colors, 2-255
  8,                   // k, working pixels per stitch; keep 8
  PatternStyle.Photo   // PatternStyle.Photo or PatternStyle.Graphic
);

pattern.width();        // stitches
pattern.height();       // stitches
pattern.indices();      // Uint16Array, one legend index per stitch, row by row
pattern.legend_json();  // [{"code","name","rgb":[r,g,b],"count"}, ...]
pattern.free();         // release WASM memory when done
```

Errors are thrown as JavaScript exceptions with a text message.

Centimeters are converted with `stitches = round(cm * count / 2.54)`; for example 20 cm on 14 count is 110 stitches.

Typical time in the browser: about 0.4 s for a photo at 160 stitches and 30 colors.

## Known limitations

- The number of colors is an upper limit: very similar colors may end up on the same DMC thread.
- Details thinner than about half a stitch cannot be preserved; text needs letters at least about 5-7 stitches tall.
- Small isolated highlights (for example a light reflection) are kept, because a simple rule cannot tell them apart from parts of thin letters. They are meant to be fixed by manual editing.
- Transparency is not supported; the alpha channel is ignored.
- The thresholds in the pipeline were tuned on a small set of test images.

## License

The repository is MIT licensed. Note that `imagequant` is licensed under GPL-3.0-or-later, which may affect how a compiled build can be distributed. Clarify this before publishing the project.