#!/usr/bin/env bash
set -euo pipefail

ROOT=/workspace
OUTPUT="$ROOT/dist"
TAURI_DIR="$ROOT/client/src-tauri"

mkdir -p \
  "$OUTPUT/server/linux-x64" \
  "$OUTPUT/server/linux-arm64" \
  "$OUTPUT/server/windows-x64" \
  "$OUTPUT/client/linux-x64" \
  "$OUTPUT/client/windows-x64" \
  "$OUTPUT/client/android"

echo "Building Hackforum server for Linux x64..."
cargo build --locked --release -p hackforum-server
install -m 755 "$ROOT/target/release/hackforum-server" \
  "$OUTPUT/server/linux-x64/hackforum-server"

echo "Building Hackforum server for Linux ARM64..."
CC_aarch64_unknown_linux_gnu=aarch64-linux-gnu-gcc \
AR_aarch64_unknown_linux_gnu=aarch64-linux-gnu-ar \
CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER=aarch64-linux-gnu-gcc \
  cargo build --locked --release -p hackforum-server \
    --target aarch64-unknown-linux-gnu
install -m 755 "$ROOT/target/aarch64-unknown-linux-gnu/release/hackforum-server" \
  "$OUTPUT/server/linux-arm64/hackforum-server"

echo "Building Hackforum server for Windows x64..."
CC_x86_64_pc_windows_gnu=x86_64-w64-mingw32-gcc \
AR_x86_64_pc_windows_gnu=x86_64-w64-mingw32-gcc-ar \
CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER=x86_64-w64-mingw32-gcc \
  cargo build --locked --release -p hackforum-server \
    --target x86_64-pc-windows-gnu
install -m 755 "$ROOT/target/x86_64-pc-windows-gnu/release/hackforum-server.exe" \
  "$OUTPUT/server/windows-x64/hackforum-server.exe"

echo "Generating desktop and Android app icons..."
(cd "$TAURI_DIR" && cargo tauri icon "$TAURI_DIR/icons/icon.png")
if [[ -n "${HOST_UID:-}" && -n "${HOST_GID:-}" ]]; then
  chown -R "$HOST_UID:$HOST_GID" "$TAURI_DIR/icons"
fi

echo "Building Linux x64 desktop package..."
(cd "$TAURI_DIR" && cargo tauri build --bundles deb)
find "$ROOT/target/release/bundle/deb" -maxdepth 1 -type f -name '*.deb' \
  -exec cp -t "$OUTPUT/client/linux-x64" {} +

echo "Building Windows x64 desktop installer (NSIS)..."
(cd "$TAURI_DIR" && cargo tauri build \
  --runner cargo-xwin \
  --target x86_64-pc-windows-msvc \
  --bundles nsis)
find "$ROOT/target/x86_64-pc-windows-msvc/release/bundle/nsis" \
  -maxdepth 1 -type f -name '*.exe' \
  -exec cp -t "$OUTPUT/client/windows-x64" {} +

echo "Initializing the Android project if needed..."
if [[ ! -f "$TAURI_DIR/gen/android/app/src/main/AndroidManifest.xml" ]]; then
  (cd "$TAURI_DIR" && cargo tauri android init)
fi

ANDROID_MANIFEST="$TAURI_DIR/gen/android/app/src/main/AndroidManifest.xml"
python3 - "$ANDROID_MANIFEST" <<'PY'
from pathlib import Path
import re
import sys

manifest = Path(sys.argv[1])
contents = manifest.read_text()
attribute = 'android:usesCleartextTraffic="true"'
if "android:usesCleartextTraffic=" in contents:
    contents = re.sub(
        r'android:usesCleartextTraffic="[^"]*"',
        attribute,
        contents,
        count=1,
    )
else:
    contents = contents.replace("<application", f"<application {attribute}", 1)
manifest.write_text(contents)
PY

echo "Building Android APKs for all supported ABIs..."
(cd "$TAURI_DIR" && cargo tauri android build --apk --debug --split-per-abi)
find "$TAURI_DIR/gen/android/app/build/outputs/apk" \
  -type f -name '*.apk' \
  -exec cp -t "$OUTPUT/client/android" {} +

if [[ -n "${HOST_UID:-}" && -n "${HOST_GID:-}" ]]; then
  chown -R "$HOST_UID:$HOST_GID" "$OUTPUT"
fi

echo
echo "Build outputs:"
find "$OUTPUT" -type f -printf '  %P\n' | sort

