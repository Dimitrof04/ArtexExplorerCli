#!/usr/bin/env bash
set -uo pipefail

REPO_DIR="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
RELEASES_DIR="$REPO_DIR/releases"
LOG_DIR="$RELEASES_DIR/logs"
BIN_NAME="ArtexExplorerCLI"

TARGETS=(
  x86_64-pc-windows-msvc
  i686-pc-windows-msvc
  aarch64-pc-windows-msvc
  x86_64-pc-windows-gnu
  x86_64-unknown-linux-gnu
  x86_64-unknown-linux-musl
  aarch64-unknown-linux-gnu
  aarch64-unknown-linux-musl
  i686-unknown-linux-gnu
)

export PATH="${CARGO_HOME:-$HOME/.cargo}/bin:$PATH"
# cargo-xwin por padrao so baixa x86_64 e aarch64; sem "x86" o i686-msvc falha
export XWIN_ARCH="x86,x86_64,aarch64"

die() { echo "ERRO: $*" >&2; exit 1; }
has() { command -v "$1" >/dev/null 2>&1; }

has cargo  || die "cargo nao encontrado (instale via rustup)."
has rustup || die "rustup nao encontrado."
has clang  || die "clang nao encontrado. Instale clang/llvm/lld (Arch: pacman -S clang llvm lld | Debian: apt install clang llvm lld | Fedora: dnf install clang llvm lld)."

cargo zigbuild --version >/dev/null 2>&1 || cargo install --locked cargo-zigbuild || die "falha ao instalar cargo-zigbuild."
cargo xwin --version >/dev/null 2>&1     || cargo install --locked cargo-xwin     || die "falha ao instalar cargo-xwin."
rustup component add llvm-tools || echo "Aviso: nao foi possivel adicionar llvm-tools."

# Zig: usa o do sistema; se nao existir, instala localmente em .tools/
if ! has zig; then
  VENV="$REPO_DIR/.tools/zig"
  if ! compgen -G "$VENV/lib/python*/site-packages/ziglang/zig" >/dev/null; then
    has python3 || die "instale o zig ou o python3."
    python3 -m venv "$VENV" && "$VENV/bin/pip" install ziglang || die "falha ao instalar o zig."
  fi
  ZIGS=("$VENV"/lib/python*/site-packages/ziglang/zig)
  export CARGO_ZIGBUILD_ZIG_PATH="${ZIGS[0]}"
fi

mkdir -p "$LOG_DIR"
cd "$REPO_DIR" || die "nao foi possivel entrar em $REPO_DIR"

build() {
  local t="$1" ext="" cmd
  rustup target add "$t" || return 1
  case "$t" in
    *-windows-msvc) cmd=(cargo xwin build); ext=".exe" ;;
    *-windows-gnu)  # o zigcc falha no link deste alvo: usa o MinGW-w64
      has x86_64-w64-mingw32-gcc || { echo "error: instale o mingw-w64 (x86_64-w64-mingw32-gcc)"; return 1; }
      cmd=(cargo build); ext=".exe" ;;
    *)              cmd=(cargo zigbuild) ;;
  esac
  "${cmd[@]}" --release --target "$t" || return 1
  cp -f "${CARGO_TARGET_DIR:-target}/$t/release/$BIN_NAME$ext" "$RELEASES_DIR/ArtexExplorer-$t$ext"
}

OK=() FAILED=()
for T in "${TARGETS[@]}"; do
  echo; echo "===== $T ====="
  if build "$T" 2>&1 | tee "$LOG_DIR/$T.log"; then OK+=("$T"); else FAILED+=("$T"); fi
done

echo
echo "Sucesso: ${#OK[@]}/${#TARGETS[@]}"
if [ "${#FAILED[@]}" -gt 0 ]; then
  for T in "${FAILED[@]}"; do
    echo; echo "--- FALHOU: $T (log: $LOG_DIR/$T.log)"
    grep -m5 -A3 -E '^error' "$LOG_DIR/$T.log" || tail -n 8 "$LOG_DIR/$T.log"
  done
  exit 1
fi
ls -1 "$RELEASES_DIR"

# sudo pacman -S --needed rustup clang llvm lld mingw-w64-gcc zig cargo-zigbuild
# rustup default stable