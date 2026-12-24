# Glass Villa

A modern glass villa with pool and garden, built in Rust with Bevy 0.20.1, compiled to
WebAssembly and drawn with WebGL2. All geometry, textures and sky are generated in code,
so there are no asset files.

## Build locally

    rustup target add wasm32-unknown-unknown
    cargo install wasm-bindgen-cli --version 0.2.130
    ./package.py            # writes dist/glass-villa.html
    ./package.py --final    # smaller file; much slower, wants several GB of free memory
    ./package.py --quick    # skips the size optimiser while you experiment

`wasm-opt` (from binaryen) is used if installed. Built here with Rust 1.97.

## GitHub Pages

The `Build and deploy Glass Villa` GitHub Actions workflow builds the Rust project for
WebAssembly, packages the app as a self-contained HTML page, and deploys it to GitHub Pages.
For reliable CI builds across Binaryen versions, the workflow uses the documented `--quick`
packaging mode (without the optional size optimizer). It runs on pushes to `main` and can also
be started manually from the Actions tab.

## Layout

| File | Contents |
| --- | --- |
| `src/house.rs` | walls, glazing, rooms, furniture |
| `src/garden.rs` | pool, deck, driveway, planting, fire pit |
| `src/geo.rs` | mesh building and baked corner shading |
| `src/textures.rs` | procedural materials |
| `src/lighting.rs` | sky, sun, lamps, day / sunset / night |
| `src/water.rs`, `src/water.wesl` | pool water and its reflection |
| `src/camera.rs` | orbit controls and preset views |
| `web/template.html` | page, buttons and loader |
