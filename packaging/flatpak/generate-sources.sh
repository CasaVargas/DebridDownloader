#!/usr/bin/env bash
# Writes the offline sources the Flatpak manifest needs, next to it:
#   cargo-sources.json  from src-tauri/Cargo.lock    (flatpak-cargo-generator)
#   node-sources.json   from package-lock.json       (flatpak-node-generator)
#   shared-modules/     flathub/shared-modules, for libayatana-appindicator
# Rerun after Cargo.lock or package-lock.json changes. Needs Python 3.11+ (python3, or set PYTHON), git and curl.
set -euo pipefail

HERE="$(cd "$(dirname "$0")" && pwd)"
ROOT="$(cd "$HERE/../.." && pwd)"

# Pinned so a manifest build is reproducible; bump deliberately.
TOOLS_REV=9d86d336a39b9af38b86f114b6ce5820fe260f91
SHARED_MODULES_REV=34add58f536223b780a3c9f077980cdaa51fc81f

WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT

"${PYTHON:-python3}" -m venv "$WORK/venv"
"$WORK/venv/bin/pip" install --quiet aiohttp tomlkit PyYAML \
  "git+https://github.com/flatpak/flatpak-builder-tools.git@${TOOLS_REV}#subdirectory=node"
curl -fsSL -o "$WORK/flatpak-cargo-generator.py" \
  "https://raw.githubusercontent.com/flatpak/flatpak-builder-tools/${TOOLS_REV}/cargo/flatpak-cargo-generator.py"

"$WORK/venv/bin/python" "$WORK/flatpak-cargo-generator.py" "$ROOT/src-tauri/Cargo.lock" -o "$HERE/cargo-sources.json"
"$WORK/venv/bin/flatpak-node-generator" npm "$ROOT/package-lock.json" -o "$HERE/node-sources.json"

if [ ! -d "$HERE/shared-modules/.git" ]; then
  rm -rf "$HERE/shared-modules"
  git clone --quiet https://github.com/flathub/shared-modules.git "$HERE/shared-modules"
fi
git -C "$HERE/shared-modules" fetch --quiet origin "$SHARED_MODULES_REV"
git -C "$HERE/shared-modules" checkout --quiet "$SHARED_MODULES_REV"

echo "Wrote $HERE/cargo-sources.json, $HERE/node-sources.json and $HERE/shared-modules"
