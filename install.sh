#!/usr/bin/env bash
# ArtexExplorer installer (Linux, macOS, Termux)
#   bash installnew.sh               interactive menu
#   bash installnew.sh --AutoUpd     git pull + rebuild, no questions, installs no packages
#   bash installnew.sh --AutoInstall default install, no questions (used by the in-app updater)

# started with "sh file.sh": restart under bash
if [ -z "${BASH_VERSION:-}" ]; then
    [ -f "$0" ] && exec bash "$0" "$@"
    echo "Please run this installer with bash." >&2
    exit 1
fi
set +o posix

# Optional packages: add a name here and it shows up in the menu
OPTIONAL=(cava vim neovim code python python3)

REPO_URL="https://github.com/Dimitrof04/ArtexExplorerCli.git"
LOG="${TMPDIR:-/tmp}/artex-install.$$.log"
PM="" SUDO="" ROOT="/usr/local" BIN="" PROJECT=""
TERMUX=0 MAC=0 UI=0
RUST="cargo" UPDATE_SYSTEM=1
SELECTED=() WARNINGS=()

has()  { command -v "$1" >/dev/null 2>&1; }
warn() { WARNINGS+=("$1"); echo "  [WARN] $1"; }
load_cargo_env() { [ -f "$HOME/.cargo/env" ] && . "$HOME/.cargo/env"; return 0; }

ui_start() { UI=1; tput smcup 2>/dev/null; tput civis 2>/dev/null; }
ui_stop()  { [ "$UI" -eq 1 ] || return 0; UI=0; tput cnorm 2>/dev/null; tput rmcup 2>/dev/null; }
trap ui_stop EXIT
trap 'exit 130' INT TERM

die() {
    ui_stop
    printf '\n  [ERROR] %s\n' "$1" >&2
    [ -s "$LOG" ] && { echo "  Last log lines ($LOG):" >&2; tail -n 15 "$LOG" >&2; }
    exit 1
}

# step "message" command...   output goes to the log
step() {
    local msg="$1"; shift
    printf '  [ .. ] %s' "$msg"
    if "$@" </dev/null >>"$LOG" 2>&1; then
        printf '\r  [ OK ] %s\n' "$msg"
    else
        printf '\r  [FAIL] %s\n' "$msg"
        return 1
    fi
}

# ---------- TUI ----------
TITLE_BIG=(
'   █████╗ ██████╗ ████████╗███████╗██╗  ██╗'
'  ██╔══██╗██╔══██╗╚══██╔══╝██╔════╝╚██╗██╔╝'
'  ███████║██████╔╝   ██║   █████╗   ╚███╔╝ '
'  ██╔══██║██╔══██╗   ██║   ██╔══╝   ██╔██╗ '
'  ██║  ██║██║  ██║   ██║   ███████╗██╔╝ ██╗'
'  ╚═╝  ╚═╝╚═╝  ╚═╝   ╚═╝   ╚══════╝╚═╝  ╚═╝'
'            E X P L O R E R                '
)

# draw CURSOR "item" ...   uses the SUB array as the text under the title
draw() {
    local cur=$1; shift
    local items=("$@") title=("ArtexExplorer") rows cols width=0 top left i line mark
    read -r rows cols < <(stty size 2>/dev/null)
    rows=${rows:-24} cols=${cols:-80}
    [ "$cols" -ge 30 ] && [ "$rows" -ge $(( ${#items[@]} + ${#SUB[@]} + 9 )) ] && title=("${TITLE_BIG[@]}")

    for line in "${items[@]}" "${SUB[@]}"; do
        [ $(( ${#line} + 2 )) -gt "$width" ] && width=$(( ${#line} + 2 ))
    done
    top=$(( (rows - ${#title[@]} - ${#SUB[@]} - ${#items[@]} - 2) / 2 )); [ "$top" -lt 0 ] && top=0
    left=$(( (cols - width) / 2 )); [ "$left" -lt 0 ] && left=0

    printf '\033[H\033[2J'
    for ((i = 0; i < top; i++)); do echo; done
    i=$(( (cols - ${#title[0]}) / 2 )); [ "$i" -lt 0 ] && i=0
    for line in "${title[@]}"; do printf '%*s%s\n' "$i" '' "$line"; done
    echo
    for line in "${SUB[@]}"; do printf '%*s%s\n' "$left" '' "$line"; done
    [ "${#SUB[@]}" -gt 0 ] && echo
    for i in "${!items[@]}"; do
        mark='  '; [ "$i" -eq "$cur" ] && mark='> '
        if [ "$i" -eq "$cur" ]; then
            printf '%*s\033[7m%s%s\033[0m\n' "$left" '' "$mark" "${items[$i]}"
        else
            printf '%*s%s%s\n' "$left" '' "$mark" "${items[$i]}"
        fi
    done
}

# sets KEY to: up, down, enter, quit or empty
read_key() {
    local k rest="" wait=1
    [ "${BASH_VERSINFO[0]}" -ge 4 ] && wait=0.1
    IFS= read -rsn1 k || { KEY=quit; return; }
    if [ "$k" = $'\033' ]; then
        IFS= read -rsn2 -t "$wait" rest
        case "$rest" in '[A'|'OA') KEY=up ;; '[B'|'OB') KEY=down ;; '') KEY=quit ;; *) KEY="" ;; esac
        return
    fi
    case "$k" in
        ''|' ') KEY=enter ;;
        w|k) KEY=up ;;
        s|j) KEY=down ;;
        q) KEY=quit ;;
        *) KEY="" ;;
    esac
}

# menu START "item" ...   result in CHOICE (-1 = back/quit)
menu() {
    local cur=$1; shift
    while :; do
        draw "$cur" "$@"
        read_key
        case "$KEY" in
            up)    cur=$(( (cur - 1 + $#) % $# )) ;;
            down)  cur=$(( (cur + 1) % $# )) ;;
            enter) CHOICE=$cur; return ;;
            quit)  CHOICE=-1; return ;;
        esac
    done
}

box() { [ "$1" = 1 ] && echo "[X]" || echo "[ ]"; }

# returns 0 = install, 1 = back
select_screen() {
    local cur=0 n=${#OPTIONAL[@]} i items a b
    while :; do
        a=0 b=0; [ "$RUST" = cargo ] && a=1 || b=1
        items=("[X] git (required)" "$(box $a) cargo  (cargo or rustup)")
        if [ "$TERMUX" -eq 1 ]; then items+=("[-] rustup (not available on Termux)")
        else items+=("$(box $b) rustup (one of these two)"); fi
        for ((i = 0; i < n; i++)); do
            items+=("$(box "${SELECTED[$i]}") ${OPTIONAL[$i]} (optional)")
        done
        items+=("Install ArtexExplorer" "$(box $UPDATE_SYSTEM) Update System (optional)" "Back")

        SUB=("Arrows/WS: move   Enter/Space: select")
        menu "$cur" "${items[@]}"
        cur=$CHOICE
        case "$cur" in
            -1) return 1 ;;
            0)  ;;
            1)  RUST=cargo ;;
            2)  [ "$TERMUX" -eq 0 ] && RUST=rustup ;;
            *)
                i=$(( cur - 3 ))
                if   [ "$i" -lt "$n" ];      then SELECTED[$i]=$(( 1 - SELECTED[i] ))
                elif [ "$i" -eq "$n" ];      then return 0
                elif [ "$i" -eq $((n + 1)) ]; then UPDATE_SYSTEM=$(( 1 - UPDATE_SYSTEM ))
                else return 1; fi ;;
        esac
    done
}

# ---------- system ----------
detect_system() {
    case "${PREFIX:-}" in *com.termux*) TERMUX=1 ;; esac
    [ -n "${TERMUX_VERSION:-}" ] && TERMUX=1
    if [ "$TERMUX" -eq 1 ]; then PM=pkg; ROOT="$PREFIX"; return; fi
    [ "$(id -u)" -ne 0 ] && SUDO=sudo
    if [ "$(uname -s)" = Darwin ]; then
        MAC=1
        [ -x /opt/homebrew/bin/brew ] && PATH="$PATH:/opt/homebrew/bin"
        has brew && PM=brew
        return
    fi
    local p
    for p in pacman apt-get dnf emerge; do
        has "$p" && { PM=$p; return; }
    done
}

pm_install() {
    case "$PM" in
        brew)    brew install "$@" ;;
        pkg)     pkg install -y "$@" ;;
        pacman)  $SUDO pacman -S --needed --noconfirm "$@" ;;
        apt-get) $SUDO apt-get install -y "$@" ;;
        dnf)     $SUDO dnf install -y "$@" ;;
        emerge)  $SUDO emerge --noreplace "$@" ;;
        *)       return 1 ;;
    esac
}

pkg_for() {
    case "$PM:$1" in
        emerge:git)     echo dev-vcs/git ;;
        emerge:cargo)   echo dev-lang/rust-bin ;;
        emerge:rustup)  echo dev-util/rustup ;;
        emerge:cava)    echo media-sound/cava ;;
        emerge:vim)     echo app-editors/vim ;;
        emerge:neovim)  echo app-editors/neovim ;;
        emerge:code)    echo app-editors/vscode ;;
        emerge:python|emerge:python3) echo dev-lang/python ;;
        pkg:cargo|pacman:cargo) echo rust ;;
        pkg:build)      echo "clang make" ;;
        pacman:build)   echo base-devel ;;
        apt-get:build)  echo build-essential ;;
        dnf:build)      echo "gcc make" ;;
        *)              echo "$1" ;;
    esac
}

update_system() {
    case "$PM" in
        pkg)     pkg upgrade -y ;;
        pacman)  $SUDO pacman -Syu --noconfirm ;;
        apt-get) $SUDO apt-get update && $SUDO apt-get upgrade -y ;;
        dnf)     $SUDO dnf upgrade -y ;;
        emerge)  $SUDO emerge --sync && $SUDO emerge -uDN @world ;;
        brew)    brew update && brew upgrade ;;
        *)       return 1 ;;
    esac
}

rustup_from_web() {
    has curl || pm_install curl || return 1
    curl --proto '=https' --tlsv1.2 -sSfL https://sh.rustup.rs -o "$LOG.rustup" || return 1
    RUSTUP_INIT_SKIP_PATH_CHECK=yes sh "$LOG.rustup" -y --profile minimal
}

# ---------- requirements ----------
install_requirements() {
    local i name
    if [ "$UPDATE_SYSTEM" -eq 1 ]; then
        step "Updating system (may take a while)" update_system || warn "System update failed."
    elif [ "$PM" = apt-get ]; then
        step "Refreshing package list" $SUDO apt-get update || true
    fi

    has git || step "Installing git" pm_install "$(pkg_for git)"
    has git || die "git is required and could not be installed."

    load_cargo_env
    if [ "$RUST" = rustup ]; then
        has rustup || step "Installing rustup" pm_install "$(pkg_for rustup)" ||
            step "Downloading rustup (rustup.rs)" rustup_from_web
        has rustup || { has rustup-init && step "Starting rustup" rustup-init -y; }
        load_cargo_env
        has rustup && step "Setting up stable toolchain" rustup default stable ||
            warn "rustup setup failed, trying the cargo already on the system."
    elif ! has cargo; then
        step "Installing cargo" pm_install "$(pkg_for cargo)" ||
            step "Downloading cargo (rustup.rs)" rustup_from_web
    fi
    load_cargo_env
    has cargo || die "cargo is not available. Open a new terminal and try again."

    if ! has cc; then
        if [ "$MAC" -eq 1 ]; then
            xcode-select --install >>"$LOG" 2>&1
            die "Finish the Apple Command Line Tools window, then run the installer again."
        fi
        # shellcheck disable=SC2046
        step "Installing C compiler" pm_install $(pkg_for build) || die "Install gcc or clang manually."
    fi

    for i in "${!OPTIONAL[@]}"; do
        name=${OPTIONAL[$i]}
        [ "${SELECTED[$i]}" -eq 1 ] || continue
        has "$name" && { echo "  [ OK ] $name (already installed)"; continue; }
        step "Installing $name" pm_install "$(pkg_for "$name")" || warn "$name was not installed."
    done
}

# ---------- project ----------
get_project() {
    local name
    for name in ArtexExplorer ArtexExplorerCli ArtexExplorerCLI; do
        if [ -f "$HOME/$name/Cargo.toml" ]; then
            PROJECT="$HOME/$name"
            step "Updating $PROJECT (git pull)" git -C "$PROJECT" pull --ff-only ||
                warn "git pull failed, building the local copy."
            return
        fi
    done
    PROJECT="$HOME/ArtexExplorer"
    step "Cloning into $PROJECT" git clone "$REPO_URL" "$PROJECT" || die "git clone failed."
}

# build_and_install ask|noask
build_and_install() {
    local mode=$1 out old dest sudo_cmd=""
    old=$(command -v ArtexExplorer 2>/dev/null)
    dest=${old:-$ROOT/bin/ArtexExplorer}
    out=$(mktemp -d "${TMPDIR:-/tmp}/artex.XXXXXX") || die "Could not create a temporary folder."

    echo; echo "  Building ArtexExplorer..."; echo
    cargo install --path "$PROJECT" --root "$out" --locked --force </dev/null || {
        rm -rf "$out"
        die "Build failed. $(cargo --version) may be too old (1.85+ needed): try the rustup option."
    }

    if [ ! -w "$(dirname "$dest")" ]; then
        if [ -n "$SUDO" ] && { [ "$mode" = ask ] && sudo -v || sudo -n true 2>/dev/null; }; then
            sudo_cmd=sudo
        else
            dest="$HOME/.local/bin/ArtexExplorer"
            warn "No permission for the system folder, installing to $dest"
            [ -n "$old" ] && [ "$old" != "$dest" ] && warn "The old copy at $old is still there."
        fi
    fi
    # copy + rename, so it also works while ArtexExplorer is running
    $sudo_cmd mkdir -p "$(dirname "$dest")" &&
        $sudo_cmd cp "$out/bin/ArtexExplorer" "$dest.new" &&
        $sudo_cmd mv -f "$dest.new" "$dest" || { rm -rf "$out"; die "Could not copy the binary to $dest"; }
    rm -rf "$out"
    BIN="$dest"
}

main() {
    local arg mode=menu i
    for arg in "$@"; do
        case "$arg" in
            --AutoUpd)     mode=update ;;
            --AutoInstall) mode=auto ;;
            *) die "Unknown option: $arg" ;;
        esac
    done
    [ -n "${SUDO_USER:-}" ] && die "Run without sudo. The password is asked only when needed."
    : >"$LOG"
    detect_system
    for i in "${!OPTIONAL[@]}"; do SELECTED[$i]=1; done

    if [ "$mode" = update ]; then
        export GIT_TERMINAL_PROMPT=0
        load_cargo_env
        has git   || die "git not found. Run the installer without --AutoUpd first."
        has cargo || die "cargo not found. Run the installer without --AutoUpd first."
        get_project
        build_and_install noask
        echo; echo "  ArtexExplorer updated: $BIN"
        exit 0
    fi

    if [ "$mode" = auto ]; then
        UPDATE_SYSTEM=0
    else
        # "curl ... | bash": stdin is the script, so read keys from the terminal
        [ -t 0 ] || exec </dev/tty || die "No terminal available for the menu."
        ui_start
        while :; do
            SUB=()
            menu 0 "Install" "Exit"
            [ "$CHOICE" -eq 0 ] || exit 0
            select_screen && break
        done
        ui_stop
    fi

    [ "$mode" = menu ] && [ -n "$SUDO" ] && [ "$PM" != brew ] && { sudo -v || warn "No root access."; }
    echo
    install_requirements
    get_project
    if [ "$mode" = auto ]; then
        build_and_install noask
        echo; echo "  Installation successful!"
        exit 0
    fi
    build_and_install ask

    SUB=("Installed successfully!")
    [ "${#WARNINGS[@]}" -gt 0 ] && SUB+=("" "Warnings:" "${WARNINGS[@]}")
    ui_start
    menu 0 "Open ArtexExplorer" "Exit"
    ui_stop
    [ "$CHOICE" -eq 0 ] && { cd "$HOME" && exec "$BIN"; }
    exit 0
}

# everything runs inside main: git pull may change this file while it runs
main "$@"; exit 