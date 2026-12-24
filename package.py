#!/usr/bin/env python3
"""Build the Rust crate and pack everything into one self-contained HTML file."""
import base64, gzip, os, pathlib, shutil, subprocess, sys

root = pathlib.Path(__file__).resolve().parent
dist = root / "dist"
dist.mkdir(exist_ok=True)

def run(*cmd):
    subprocess.run([str(c) for c in cmd], check=True, cwd=root)

# --final: the slower, size-optimised build (needs about 7 GB of memory to itself)
final = "--final" in sys.argv
if final:
    os.environ["CARGO_TARGET_DIR"] = str(root / "target-dist")
    run(root / "build.sh", "--profile", "dist")
    built = root / "target-dist/wasm32-unknown-unknown/dist/villa.wasm"
else:
    run(root / "build.sh")
    built = root / "target/wasm32-unknown-unknown/release/villa.wasm"
bindgen = shutil.which("wasm-bindgen") or pathlib.Path.home() / ".cargo/bin/wasm-bindgen"
run(bindgen, "--target", "no-modules", "--no-typescript", "--out-dir", dist,
    built)
wasm_opt = shutil.which("wasm-opt") or root / "node_modules/.bin/wasm-opt"
small = dist / "villa_small.wasm"
if "--quick" in sys.argv:  # skip the slow optimiser while iterating
    shutil.copy(dist / "villa_bg.wasm", small)
elif not pathlib.Path(wasm_opt).exists():
    print("wasm-opt not found (install binaryen for a smaller page)")
    shutil.copy(dist / "villa_bg.wasm", small)
else:
    run(wasm_opt, "-Os", "--enable-bulk-memory", "--enable-nontrapping-float-to-int", "--enable-sign-ext",
    "--enable-mutable-globals", "--enable-reference-types", "--enable-multivalue",
    "--enable-bulk-memory-opt", "--enable-call-indirect-overlong",
    "--strip-debug", "--strip-producers", dist / "villa_bg.wasm", "-o", small)

payload = base64.b64encode(gzip.compress(small.read_bytes(), 9, mtime=0)).decode()
glue = (dist / "villa.js").read_text()
assert "</script" not in glue
page = (root / "web/template.html").read_text().replace("__JS__", glue).replace("__WASM__", payload)
(dist / "glass-villa.html").write_text(page)
print(f"wasm {small.stat().st_size / 1e6:.1f} MB, page {len(page) / 1e6:.1f} MB")
