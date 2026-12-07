# stepancheg.github.io

Personal site for [Stepan Koltsov](https://github.com/stepancheg): a static page with a small countryside — field, trees, a halt, and trains passing in opposite directions. Each road has a passenger train that calls at the station and a longer freight that runs through, held at a red signal when the block ahead is occupied. The scene is simulated and drawn by a Rust program compiled to WebAssembly, using WebGL2. Nothing here needs a server.

The published files are `index.html` and `pkg/`. GitHub Pages serves them from the root of the default branch.

## Build

Requirements: a recent stable Rust toolchain and [`wasm-pack`](https://rustwasm.github.io/wasm-pack/installer/).

```bash
./build.sh
```

That is:

```bash
rustup target add wasm32-unknown-unknown
wasm-pack build --release --target web --no-typescript --out-dir pkg
```

`wasm-pack` writes `pkg/countryside.js` and `pkg/countryside_bg.wasm`. Commit both with `index.html` so the site can be served as-is.

## Preview

Fetch of `.wasm` does not work from `file://`. From the repo root:

```bash
python3 -m http.server 8080
```

Then open <http://localhost:8080>. Drag to orbit, scroll to zoom, or use the arrow keys. `prefers-reduced-motion` turns off the slow automatic orbit.

## Layout

- `index.html` — full-window canvas, name, and the module loader
- `src/` — mesh generation, train motion, camera, and the WebGL2 renderer
- `pkg/` — the built WebAssembly module and its JS glue (committed)

The ground, trees, track, and trains are generated in Rust. Each frame the wasm module advances the trains (they wrap around inside the fog so the loop never pops on screen), updates the camera, renders a shadow map, and draws the scene.
