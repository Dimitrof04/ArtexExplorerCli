#!/usr/bin/env sh
# Instalador do ArtexExplorer (Linux, macOS e Termux)
# uso: sh install.sh [--AutoInstall]

REPO_URL="https://github.com/Dimitrof04/ArtexExplorerCli.git"
LOG="${TMPDIR:-/tmp}/artex-install.$$.log"
PM=""
SUDO=""
TERMUX=0
MAC=0
AUTO=0

# ---------- interface ----------
header() {
    [ "$AUTO" -eq 0 ] && [ -t 1 ] && printf '\033[2J\033[H'
    echo "+------------------------------------------+"
    echo "|         ArtexExplorer  Installer         |"
    echo "+------------------------------------------+"
    echo
}

die() {
    echo
    echo "  [ERRO] $1" >&2
    if [ -s "$LOG" ]; then
        echo "  Ultimas linhas do log ($LOG):" >&2
        tail -n 15 "$LOG" >&2
    fi
    exit 1
}

# step "mensagem" comando...  (a saida vai para o log)
step() {
    msg="$1"; shift
    printf '  [ .. ] %s' "$msg"
    if "$@" >>"$LOG" 2>&1; then
        printf '\r  [ OK ] %s\n' "$msg"
    else
        printf '\r  [FAIL] %s\n' "$msg"
        return 1
    fi
}

ask() {
    printf '\n  Escolha: '
    read -r answer || exit 1
}

has() { command -v "$1" >/dev/null 2>&1; }

load_cargo_env() {
    # shellcheck disable=SC1091
    [ -f "$HOME/.cargo/env" ] && . "$HOME/.cargo/env"
    return 0
}

# ---------- sistema ----------
detect_system() {
    case "${PREFIX:-}" in *com.termux*) TERMUX=1 ;; esac
    [ -n "${TERMUX_VERSION:-}" ] && TERMUX=1

    if [ "$TERMUX" -eq 1 ]; then
        PM="pkg"
        ROOT="$PREFIX"
        return
    fi

    ROOT="/usr/local"
    [ "$(id -u)" -ne 0 ] && SUDO="sudo"

    if [ "$(uname -s)" = "Darwin" ]; then
        MAC=1
        # o brew pode estar fora do PATH no Apple Silicon
        [ -x /opt/homebrew/bin/brew ] && PATH="$PATH:/opt/homebrew/bin"
        if has brew; then PM="brew"; else PM="macos"; fi
        return
    fi
    for pm in pacman apt-get dnf emerge; do
        if has "$pm"; then PM="$pm"; return; fi
    done
    die "Nenhum gerenciador suportado (pacman, apt, dnf, emerge)."
}

pm_install() {
    case "$PM" in
        brew)    brew install "$@" ;;   # brew nao aceita sudo
        macos)   return 1 ;;
        pkg)     pkg install -y "$@" ;;
        pacman)  $SUDO pacman -S --needed --noconfirm "$@" ;;
        apt-get) $SUDO apt-get update && $SUDO apt-get install -y "$@" ;;
        dnf)     $SUDO dnf install -y "$@" ;;
        emerge)  $SUDO emerge --noreplace "$@" ;;
    esac
}

pkg_for() {
    case "$PM:$1" in
        emerge:git)   echo "dev-vcs/git" ;;
        *:git)        echo "git" ;;
        pkg:cargo)    echo "rust" ;;
        pacman:cargo) echo "rust" ;;
        emerge:cargo) echo "dev-lang/rust-bin" ;;
        *:cargo)      echo "cargo" ;;
        emerge:rustup) echo "dev-util/rustup" ;;
        *:rustup)     echo "rustup" ;;
        pkg:build)    echo "clang make" ;;
        pacman:build) echo "base-devel" ;;
        apt-get:build) echo "build-essential" ;;
        dnf:build)    echo "gcc make" ;;
    esac
}

# ---------- menu ----------
menu() {
    while :; do
        header
        echo "  Sistema: $PM"
        echo
        echo "  O que voce quer instalar?"
        echo "  [x] git (obrigatorio)"
        echo
        echo "  1) git + cargo"
        if [ "$TERMUX" -eq 1 ]; then
            echo "  -) git + rustup (indisponivel no Termux)"
        else
            echo "  2) git + rustup"
        fi
        echo "  0) Sair"
        ask
        case "$answer" in
            1) RUST="cargo"; return ;;
            2) if [ "$TERMUX" -eq 0 ]; then RUST="rustup"; return; fi ;;
            0) exit 0 ;;
        esac
    done
}

# ---------- instalacao ----------
# no macOS o compilador e o linker vem das Command Line Tools
install_clt() {
    xcode-select -p >/dev/null 2>&1 && return
    echo "  Instalando as Command Line Tools da Apple..."
    xcode-select --install >>"$LOG" 2>&1
    if [ "$AUTO" -eq 1 ]; then
        # espera ate 30 min a instalacao da Apple terminar
        echo "  Conclua a janela que abriu; a instalacao continua sozinha."
        tries=0
        while ! xcode-select -p >/dev/null 2>&1 && [ "$tries" -lt 180 ]; do
            sleep 10
            tries=$((tries + 1))
        done
    else
        printf '  Conclua a janela que abriu e aperte Enter. '
        read -r _ || exit 1
    fi
    xcode-select -p >/dev/null 2>&1 || die "Command Line Tools nao instaladas."
}

install_git() {
    if [ "$PM" = "macos" ]; then
        has git || die "git nao encontrado."
        echo "  [ OK ] git (Command Line Tools)"
        return
    fi
    # shellcheck disable=SC2046
    step "Instalando git" pm_install $(pkg_for git) && return
    has git || die "Nao foi possivel instalar o git."
    echo "         git ja existe, continuando."
}

install_cargo() {
    # no modo automatico, aproveita o cargo que ja existe
    if [ "$AUTO" -eq 1 ]; then
        load_cargo_env
        if cargo --version >/dev/null 2>&1; then
            echo "  [ OK ] cargo (ja instalado)"
            return
        fi
    fi
    if [ "$PM" = "macos" ]; then
        load_cargo_env
        has cargo && return
        step "Instalando cargo (rustup.rs, perfil minimo)" rustup_from_web --profile minimal ||
            die "Nao foi possivel instalar o cargo."
        load_cargo_env
        return
    fi
    # shellcheck disable=SC2046
    step "Instalando cargo" pm_install $(pkg_for cargo) && return
    has cargo || die "Nao foi possivel instalar o cargo."
    echo "         cargo ja existe, continuando."
}

rustup_from_web() {
    has curl || pm_install curl || return 1
    curl --proto '=https' --tlsv1.2 -sSfL https://sh.rustup.rs -o "$LOG.rustup" || return 1
    RUSTUP_INIT_SKIP_PATH_CHECK=yes sh "$LOG.rustup" -y "$@"
}

install_rustup() {
    load_cargo_env
    if ! has rustup; then
        if [ "$MAC" -eq 0 ]; then
            # shellcheck disable=SC2046
            step "Instalando rustup" pm_install $(pkg_for rustup) ||
                echo "         pacote indisponivel, usando rustup.rs."
        fi
        if ! has rustup && has rustup-init; then
            step "Iniciando rustup" rustup-init -y
        fi
        load_cargo_env
        if ! has rustup; then
            step "Baixando rustup (rustup.rs)" rustup_from_web || die "Falha ao instalar o rustup."
            load_cargo_env
        fi
    fi
    step "Configurando toolchain stable" rustup default stable || die "Falha no 'rustup default stable'."
}

# opcional: se falhar, a instalacao continua
install_cava() {
    [ "$CAVA" -eq 1 ] || return 0
    case "$PM" in
        emerge) pkg="media-sound/cava" ;;
        macos)  echo "  Aviso: cava no macOS precisa do Homebrew (brew install cava)."; return 0 ;;
        *)      pkg="cava" ;;
    esac
    step "Instalando cava (opcional)" pm_install "$pkg" ||
        echo "         nao foi possivel instalar o cava, continuando."
}

# ---------- projeto ----------
find_project() {
    for name in ArtexExplorer ArtexExplorerCli ArtexExplorerCLI; do
        if [ -f "$HOME/$name/Cargo.toml" ]; then
            PROJECT="$HOME/$name"
            step "Atualizando $PROJECT" git -C "$PROJECT" pull --ff-only ||
                echo "         git pull falhou, usando a copia local."
            return
        fi
    done
    PROJECT="$HOME/ArtexExplorer"
    step "Clonando em $PROJECT" git clone "$REPO_URL" "$PROJECT" || die "Falha no git clone."
}

build_and_install() {
    cd "$PROJECT" || die "Nao consegui entrar em $PROJECT"
    step "Baixando dependencias" cargo fetch || die "Falha no cargo fetch."
    echo
    echo "  Compilando e instalando em $ROOT/bin ..."
    echo

    if [ -z "$SUDO" ]; then
        cargo install --path . --root "$ROOT" --locked --force || die "Falha no cargo install."
    else
        # compila numa pasta temporaria para nao deixar arquivos do root no projeto
        sudo -v || die "Sem permissao de root."
        tmp="$(mktemp -d /var/tmp/artex.XXXXXX)" || die "Falha ao criar pasta temporaria."
        status=0
        sudo env "PATH=$PATH" \
            "CARGO_HOME=${CARGO_HOME:-$HOME/.cargo}" \
            "RUSTUP_HOME=${RUSTUP_HOME:-$HOME/.rustup}" \
            "CARGO_TARGET_DIR=$tmp" \
            "$(command -v cargo)" install --path . --root "$ROOT" --locked --offline --force || status=1
        sudo rm -rf "$tmp"
        [ "$status" -eq 0 ] || die "Falha no cargo install."
    fi

    BIN="$ROOT/bin/ArtexExplorer"
    [ -x "$BIN" ] || die "Binario nao encontrado em $BIN"
    # remove o binario com o nome antigo
    $SUDO rm -f "$ROOT/bin/ArtexExplorerCLI"
}

finish_menu() {
    if [ "$AUTO" -eq 1 ]; then
        echo
        echo "  Installation successful!"
        return
    fi
    header
    echo "  Installation successful!"
    echo
    echo "  1) Open ArtexExplorer"
    echo "  2) Close Installer"
    while :; do
        ask
        case "$answer" in
            1) cd "$HOME" && exec "$BIN" ;;
            2) exit 0 ;;
        esac
    done
}

# tudo dentro de main: o git pull pode alterar este arquivo durante a execucao
main() {
    set -u
    for arg in "$@"; do
        case "$arg" in
            --AutoInstall) AUTO=1 ;;
            *) die "Opcao desconhecida: $arg" ;;
        esac
    done
    if [ -n "${SUDO_USER:-}" ]; then
        die "Rode sem sudo (sh install.sh). A senha sera pedida quando precisar."
    fi
    # via "curl | sh" a entrada padrao e o proprio script: le as respostas do terminal
    if [ ! -t 0 ]; then
        if [ "$AUTO" -eq 1 ]; then
            exec </dev/null
        else
            exec </dev/tty || die "Sem terminal para o menu."
        fi
    fi
    : >"$LOG"
    detect_system
    if [ "$AUTO" -eq 1 ]; then
        # git + cargo + cava, sem perguntas
        RUST="cargo"
        CAVA=1
    else
        menu
        printf '\n  Instalar o cava (visualizador de audio, opcional)? [S/n] '
        read -r answer || exit 1
        case "$answer" in [sSyY]*|"") CAVA=1 ;; *) CAVA=0 ;; esac
    fi
    header
    [ "$MAC" -eq 1 ] && install_clt
    [ -n "$SUDO" ] && { sudo -v || die "Sem permissao de root."; }
    install_git
    if [ "$RUST" = "cargo" ]; then install_cargo; else install_rustup; fi
    load_cargo_env
    if ! has cc; then
        # shellcheck disable=SC2046
        step "Instalando compilador C" pm_install $(pkg_for build) || die "Instale o gcc/clang manualmente."
    fi
    has cargo || die "cargo indisponivel. Abra um novo terminal e rode de novo."
    install_cava
    find_project
    build_and_install
    finish_menu
}

main "$@"; exit