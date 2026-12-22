#!/usr/bin/env sh
git pull

set -eu

REPO_DIR="$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)"
BIN_PATH="$REPO_DIR/target/release/ArtexExplorerCLI"
LINK_PATH="/usr/local/bin/ArtexExplorer"

if [ "$(id -u)" -eq 0 ]; then SUDO=""; else SUDO="sudo"; fi
PM=""

load_cargo_env() {
    if [ -f "$HOME/.cargo/env" ]; then
        # shellcheck disable=SC1091
        . "$HOME/.cargo/env"
    fi
}

# ---------- gerenciador de pacotes ----------
detect_pm() {
    for pm in pacman apt-get dnf emerge; do
        if command -v "$pm" >/dev/null 2>&1; then
            PM="$pm"
            return
        fi
    done
}

choose_pm() {
    echo "Nao consegui detectar o gerenciador de pacotes."
    while [ -z "$PM" ]; do
        echo "  1) pacman   2) apt   3) dnf   4) emerge   5) nenhum (usar rustup.rs)"
        printf "Escolha [1-5]: "
        read -r answer || exit 1
        case "$answer" in
            1) PM="pacman" ;;
            2) PM="apt-get" ;;
            3) PM="dnf" ;;
            4) PM="emerge" ;;
            5) PM="none" ;;
            *) echo "Opcao invalida." ;;
        esac
    done
}

pm_install() {
    case "$PM" in
        pacman)  $SUDO pacman -S --needed --noconfirm "$@" ;;
        apt-get) $SUDO apt-get update && $SUDO apt-get install -y "$@" ;;
        dnf)     $SUDO dnf install -y "$@" ;;
        emerge)  $SUDO emerge --noreplace "$@" ;;
        *)       return 1 ;;
    esac
}

pkg_for() {
    case "$PM:$1" in
        pacman:rustup)    echo "rustup" ;;
        pacman:cargo)     echo "rust" ;;
        pacman:build)     echo "base-devel" ;;
        apt-get:rustup)   echo "rustup" ;;
        apt-get:cargo)    echo "cargo" ;;
        apt-get:build)    echo "build-essential" ;;
        dnf:rustup)       echo "rustup" ;;
        dnf:cargo)        echo "cargo" ;;
        dnf:build)        echo "gcc make" ;;
        emerge:rustup)    echo "dev-util/rustup" ;;
        emerge:cargo)     echo "dev-lang/rust-bin" ;;
        emerge:build)     echo "" ;;
        *)                echo "" ;;
    esac
}

# ---------- instaladores ----------
install_build_tools() {
    pkgs="$(pkg_for build)"
    [ -z "$pkgs" ] && return 0
    echo "Instalando ferramentas de compilacao ($pkgs)..."
    # shellcheck disable=SC2086
    pm_install $pkgs
}

install_rustup() {
    echo "Instalando rustup..."
    pkgs="$(pkg_for rustup)"
    # shellcheck disable=SC2086
    if [ -n "$pkgs" ] && pm_install $pkgs; then
        if command -v rustup-init >/dev/null 2>&1 && [ ! -d "$HOME/.cargo/bin" ]; then
            rustup-init -y
        fi
        load_cargo_env
        rustup default stable
    else
        echo "Usando o instalador oficial (rustup.rs)..."
        if ! command -v curl >/dev/null 2>&1; then
            echo "Erro: curl nao encontrado, instale-o e rode de novo." >&2
            exit 1
        fi
        curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y
        load_cargo_env
    fi
}

install_cargo() {
    echo "Instalando cargo..."
    pkgs="$(pkg_for cargo)"
    # shellcheck disable=SC2086
    if [ -z "$pkgs" ] || ! pm_install $pkgs; then
        echo "Erro: nao foi possivel instalar o cargo pelo gerenciador de pacotes." >&2
        echo "Rode de novo e escolha a opcao do rustup." >&2
        exit 1
    fi
}

ask_what_to_install() {
    echo "Cargo nao encontrado. O que voce quer instalar?"
    while :; do
        echo "  1) rustup  (gerenciador do Rust; ja instala o toolchain stable com cargo)"
        echo "  2) cargo   (pacote do seu gerenciador de pacotes)"
        echo "  3) tudo    (rustup + cargo + ferramentas de compilacao)"
        printf "Escolha [1-3]: "
        read -r choice || exit 1
        case "$choice" in
            1|2|3) return ;;
            *) echo "Opcao invalida: voce precisa escolher pelo menos uma." ;;
        esac
    done
}

# ---------- dependencias ----------
load_cargo_env

if ! command -v cargo >/dev/null 2>&1; then
    detect_pm
    [ -z "$PM" ] && choose_pm
    echo "Gerenciador de pacotes: $PM"

    choice=""
    ask_what_to_install

    case "$choice" in
        1) install_rustup ;;
        2) install_cargo ;;
        3) install_build_tools; install_rustup ;;
    esac

    if ! command -v cc >/dev/null 2>&1; then
        install_build_tools || echo "Aviso: instale um compilador C (gcc) manualmente."
    fi
fi

load_cargo_env
if ! command -v cargo >/dev/null 2>&1; then
    echo "Erro: cargo continua indisponivel. Abra um novo terminal e rode de novo." >&2
    exit 1
fi

$SUDO rm -f "$BIN_PATH"

# ---------- build e link ----------
echo "[1/2] Compilando ArtexExplorerCLI em modo release..."
(cd "$REPO_DIR" && cargo build --release)

if [ ! -f "$BIN_PATH" ]; then
    echo "Erro: binario nao encontrado em $BIN_PATH" >&2
    exit 1
fi

chmod +x "$BIN_PATH"

echo "[2/2] Criando link simbolico em $LINK_PATH..."
$SUDO ln -sf "$BIN_PATH" "$LINK_PATH"

echo "Instalacao concluida! Execute: ArtexExplorer"
if [ -f "$HOME/.cargo/env" ]; then
    echo "Dica: se o cargo nao for reconhecido em novos terminais, abra um novo terminal ou rode: . \"\$HOME/.cargo/env\""
fi
