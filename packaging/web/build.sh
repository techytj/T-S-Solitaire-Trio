#!/usr/bin/env bash
# Build the web version (iPad, any tablet or browser) into target/web/, plus
#   release/TS-Solitaire-Trio-<version>-web.zip
# Serve the folder from any static web server (wasm must be sent as application/wasm).
# Needs rustup's wasm32-unknown-unknown target and lame (MP3); uses wasm-opt and rsvg-convert if present.
set -euo pipefail
cd "$(dirname "$0")/../.."
VERSION=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
OUT=target/web
ZIP=release/TS-Solitaire-Trio-$VERSION-web.zip
[ -z "${TSTRIO_DEVICE_ONLY:-}" ] || ZIP=target/web-device-only.zip
MQ=$(cargo metadata --format-version 1 | python3 -c 'import json,sys; print([p["manifest_path"] for p in json.load(sys.stdin)["packages"] if p["name"]=="macroquad"][0])')

rustup target add wasm32-unknown-unknown >/dev/null 2>&1 || true
# (the build folder's paths are left out of the file; added to .cargo/config.toml's flags)
cargo build --release --locked -p tstrio --target wasm32-unknown-unknown \
  --config "target.wasm32-unknown-unknown.rustflags=['--remap-path-prefix=$HOME=/build']"

rm -rf "$OUT" && mkdir -p "$OUT" release
WASM=target/wasm32-unknown-unknown/release/tstrio.wasm
if command -v wasm-opt >/dev/null; then
  wasm-opt -O3 --enable-bulk-memory --enable-nontrapping-float-to-int --enable-sign-ext "$WASM" -o "$OUT/tstrio.wasm"
else
  cp "$WASM" "$OUT/tstrio.wasm"
fi
cp "$(dirname "$MQ")/js/mq_js_bundle.js" "$OUT/"
cp packaging/web/{index.html,tstrio.js,backup.js,worker.js,manifest.webmanifest} "$OUT/"
# (for a public site, TSTRIO_DEVICE_ONLY=1: progress never leaves the player's device)
if [ -n "${TSTRIO_DEVICE_ONLY:-}" ]; then
  echo 'window.tstrioBackup = { restoring: false, on: () => false, changed() {}, async welcome() {}, async choose() {} };' > "$OUT/backup.js"
fi
# (a build that is only on your own server: TSTRIO_INSTALL_VERSION= the newest release on GitHub)
sed "s/@VERSION@/${TSTRIO_INSTALL_VERSION:-$VERSION}/g" packaging/web/install.js > "$OUT/install.js"
cp assets/icons/tstrio.svg "$OUT/icon.svg"
cp assets/icons/512x512.png "$OUT/icon-512.png"
if command -v rsvg-convert >/dev/null; then
  for s in 180 192; do rsvg-convert -w $s -h $s assets/icons/tstrio.svg -o "$OUT/icon-$s.png"; done
else
  for s in 180 192; do python3 -c "from PIL import Image; Image.open('assets/icons/512x512.png').resize(($s,$s), Image.LANCZOS).save('$OUT/icon-$s.png')"; done
fi
# sound effects, ready-made (the game would otherwise build them on the player's
# device at start-up): short ones as WAV, the rest as MP3
SFX_TMP=target/web-sfx && rm -rf "$SFX_TMP" && mkdir -p "$SFX_TMP" "$OUT/sfx"
SFX_OUT="$PWD/$SFX_TMP" cargo test --release --locked -p tstrio export_sfx -- --ignored --quiet >/dev/null
for w in "$SFX_TMP"/*.wav; do
  n=$(basename "$w" .wav)
  case "$n" in
    Flip-*|Pick|Place-*|Slide|Invalid|Undo|Select|Button) cp "$w" "$OUT/sfx/$n.wav" ;;
    *) lame --quiet -V 4 "$w" "$OUT/sfx/$n.mp3" ;;
  esac
done
# card and table art, drawn now instead of on the player's tablet
ART_DIR="$PWD/$OUT" cargo test --release --locked -p tstrio export_prebuilt -- --ignored --quiet >/dev/null
# the offline copy: every file, under a name that changes with every build
python3 - "$OUT" "$VERSION" <<'PY'
import hashlib, json, pathlib, sys
out, version = pathlib.Path(sys.argv[1]), sys.argv[2]
files = sorted(p for p in out.rglob("*") if p.is_file() and p.name != "sw.js")
h = hashlib.sha256()
for p in files: h.update(p.read_bytes())
sw = pathlib.Path("packaging/web/sw.js").read_text()
names = ["./"] + [str(p.relative_to(out)) for p in files]
(out / "sw.js").write_text(sw.replace("@VERSION@", version).replace("@BUILD@", h.hexdigest()[:10]).replace("@FILES@", json.dumps(names)))
PY
rm -f "$ZIP" && (cd "$OUT" && zip -qr "../../$ZIP" .)
ls -l "$OUT" "$ZIP"
