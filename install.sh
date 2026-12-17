#!/usr/bin/env sh
set -eu

REPO_DIR="$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)"
BIN_PATH="$REPO_DIR/target/release/ArtexExplorerCLI"
LINK_PATH="/usr/local/bin/ArtexExplorer"

echo "[1/2] Compilando ArtexExplorerCLI em modo release..."
(cd "$REPO_DIR" && cargo build --release)

if [ ! -f "$BIN_PATH" ]; then
    echo "Erro: binario nao encontrado em $BIN_PATH" >&2
    exit 1
fi

chmod +x "$BIN_PATH"

sudo rm -f $LINK_PATH
echo "[2/2] Criando link simbolico em $LINK_PATH..."
sudo ln -sf "$BIN_PATH" "$LINK_PATH"

echo "Instalacao concluida! Execute: ArtexExplorer"