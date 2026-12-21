#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
REPO_DIR="$SCRIPT_DIR"
RELEASES_DIR="$REPO_DIR/releases"
BIN_NAME="ArtexExplorerCLI"

# Lista unificada: Windows (MSVC / GNU) e Linux (GNU / musl)
TARGETS=(
  "x86_64-pc-windows-msvc"
  "i686-pc-windows-msvc"
  "aarch64-pc-windows-msvc"
  "x86_64-pc-windows-gnu"
  "x86_64-unknown-linux-gnu"
  "x86_64-unknown-linux-musl"
  "aarch64-unknown-linux-gnu"
  "aarch64-unknown-linux-musl"
  "i686-unknown-linux-gnu"
)

CARGO_BIN="${CARGO_HOME:-$HOME/.cargo}/bin"
if [ -d "$CARGO_BIN" ]; then
  export PATH="$CARGO_BIN:$PATH"
fi

if ! command -v cargo >/dev/null 2>&1; then
  echo "cargo nao encontrado. Instale o toolchain Rust primeiro." >&2
  exit 1
fi

if ! command -v rustup >/dev/null 2>&1; then
  echo "rustup nao encontrado. Instale o toolchain Rust primeiro." >&2
  exit 1
fi

HAS_ZIGBUILD=0
if cargo zigbuild --version >/dev/null 2>&1; then
  HAS_ZIGBUILD=1
fi

HAS_XWIN=0
if cargo xwin --version >/dev/null 2>&1; then
  HAS_XWIN=1
fi

HAS_CROSS=0
if command -v cross >/dev/null 2>&1; then
  HAS_CROSS=1
fi

mkdir -p "$RELEASES_DIR"

FAILED=()
pushd "$REPO_DIR" >/dev/null

for T in "${TARGETS[@]}"; do
  EXT=""
  if [[ "$T" == *"-windows-"* ]]; then
    EXT=".exe"
  fi

  echo ""
  echo "[$T] Adicionando alvo..."
  if ! rustup target add "$T"; then
    FAILED+=("$T")
    continue
  fi

  echo "[$T] Compilando em modo release..."
  BUILD_OK=0

    if [[ "$T" == *"-windows-msvc" ]]; then
    if [ "$HAS_XWIN" -eq 1 ]; then
      cargo xwin build --release --target "$T" && BUILD_OK=1
    else
      echo "[$T] cargo-xwin nao instalado." >&2
    fi
  elif [[ "$T" == *"-windows-gnu" ]]; then
    if [ "$HAS_ZIGBUILD" -eq 1 ]; then
      cargo zigbuild --release --target "$T" && BUILD_OK=1
    elif [ "$HAS_CROSS" -eq 1 ]; then
      cross build --release --target "$T" && BUILD_OK=1
    else
      cargo build --release --target "$T" && BUILD_OK=1
    fi
  else
    if [ "$HAS_ZIGBUILD" -eq 1 ] && [[ "$T" != "x86_64-unknown-linux-gnu" ]]; then
      cargo zigbuild --release --target "$T" && BUILD_OK=1
    elif [ "$HAS_CROSS" -eq 1 ] && [[ "$T" != "x86_64-unknown-linux-gnu" ]]; then
      cross build --release --target "$T" && BUILD_OK=1
    else
      cargo build --release --target "$T" && BUILD_OK=1
    fi
  fi

  if [ "$BUILD_OK" -ne 1 ]; then
    FAILED+=("$T")
    continue
  fi

  OUT="$REPO_DIR/target/$T/release/${BIN_NAME}${EXT}"
  if [ ! -f "$OUT" ]; then
    echo "[$T] Binario nao encontrado em: $OUT" >&2
    FAILED+=("$T")
    continue
  fi

  cp -f "$OUT" "$RELEASES_DIR/ArtexExplorer-${T}${EXT}"
done

popd >/dev/null

echo ""
if [ "${#FAILED[@]}" -gt 0 ]; then
  echo "Falhou para: ${FAILED[*]}"
  echo "Os demais arquivos estao em: $RELEASES_DIR"
  exit 1
fi

echo "Arquivos gerados em: $RELEASES_DIR"
ls -1 "$RELEASES_DIR"
