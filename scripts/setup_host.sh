#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)"
TARGET="${1:-$ROOT/esp32-findmy-integration}"
UPSTREAM_REV="374d83854f657a7fdca45f813387d99d491db0e2"

for tool in git curl 7z uv; do
  command -v "$tool" >/dev/null || { echo "Missing required tool: $tool" >&2; exit 1; }
done

if [[ ! -d "$TARGET" ]]; then
  git clone https://github.com/VibeCoderLab/esp32-findmy-integration.git "$TARGET"
fi

mkdir -p "$TARGET/.deps"
if [[ ! -d "$TARGET/.deps/os-findmy-e" ]]; then
  git clone https://github.com/sacca97/os-findmy-e.git "$TARGET/.deps/os-findmy-e"
  git -C "$TARGET/.deps/os-findmy-e" checkout --detach "$UPSTREAM_REV"
fi

for p in auth-output.patch machine-state.patch cooldown.patch; do
  if git -C "$TARGET/.deps/os-findmy-e" apply --check "$TARGET/patches/$p" 2>/dev/null; then
    git -C "$TARGET/.deps/os-findmy-e" apply "$TARGET/patches/$p"
  fi
done

if git -C "$TARGET/.deps/os-findmy-e" apply --check "$ROOT/patches/os-findmy-e-macos-x.patch" 2>/dev/null; then
  git -C "$TARGET/.deps/os-findmy-e" apply "$ROOT/patches/os-findmy-e-macos-x.patch"
fi

if [[ ! -x "$TARGET/.venv/bin/python" ]]; then
  uv venv --python 3.12 "$TARGET/.venv"
fi

# Host-only dependencies (no esptool, platformio, or bleak needed for Kindle)
uv pip install --python "$TARGET/.venv/bin/python" --no-build-isolation \
  "Anisette==1.2.4" "setuptools>=75,<85" "setuptools-scm>=8,<10" "wheel>=0.45,<1" \
  "FindMy @ https://github.com/parawanderer/FindMy.py/archive/7969003ca785658369b650f75d9e7ca519566bf6.zip"

(cd "$TARGET" && .venv/bin/python host/install_findmy.py && .venv/bin/python host/fetch_coreadi.py)
echo "Host setup complete. Next:"
echo "  cd $TARGET && ./scripts/login.sh && ./scripts/register.sh prepare --name 'Kindle' --emoji '📖' && ./scripts/register.sh apply"
