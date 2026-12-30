//! Update : Cuida da instalcao e atualizacao

use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::mpsc::{self, Receiver};
use std::thread;

// include_str! traz o texto do arquivo (include! tentaria compilar como Rust)
pub const VERSION_LOCAL: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/Version"));
pub const VERSION_URL: &str = "https://raw.githubusercontent.com/Dimitrof04/ArtexExplorerCli/refs/heads/main/Version";
pub const INSTALL_BAT_URL: &str = "https://raw.githubusercontent.com/Dimitrof04/ArtexExplorerCli/refs/heads/main/install.bat";
pub const INSTALL_SH_URL: &str = "https://raw.githubusercontent.com/Dimitrof04/ArtexExplorerCli/refs/heads/main/install.sh";
pub const RELEASES_URL: &str = "https://github.com/Dimitrof04/ArtexExplorerCli/releases/latest";

fn parse(v: &str) -> Vec<u32> {
    v.trim()
        .trim_start_matches(['v', 'V'])
        .split('.')
        .map(|p| p.parse().unwrap_or(0))
        .collect()
}

/// None = não deu pra verificar (sem internet, sem curl...)
fn check_update() -> Option<bool> {
    let out = Command::new("curl")
        .args(["-fsSL", "--max-time", "5", VERSION_URL])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let remote = String::from_utf8(out.stdout).ok()?;
    Some(parse(&remote) > parse(&local_version()))
}

/// Roda em outra thread pra não travar a UI
pub fn check_in_background() -> Receiver<bool> {
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        if let Some(has_update) = check_update() {
            let _ = tx.send(has_update);
        }
    });
    rx
}

fn home() -> Option<PathBuf> {
    let var = if cfg!(windows) { "USERPROFILE" } else { "HOME" };
    std::env::var_os(var).map(PathBuf::from)
}

/// Pasta em ~ começando com "ArtexExplorer" (ignora maiúsculas)
pub fn install_dir() -> Option<PathBuf> {
    std::fs::read_dir(home()?)
        .ok()?
        .flatten()
        .map(|e| e.path())
        .find(|p| {
            p.join(".git").is_dir()
                && p.file_name()
                    .and_then(|n| n.to_str())
                    .is_some_and(|n| n.to_lowercase().starts_with("artexexplorer"))
        })
}

/// Comando do update e a pasta onde ele deve rodar
/// Já instalou (repo em ~): git pull + script com --AutoInstall
/// Só baixou o programa: baixa o instalador e roda normal (com menu)
pub fn install_command() -> Option<(String, PathBuf)> {
    Some(match install_dir() {
        Some(dir) => {
            let script = if cfg!(windows) { ".\\install.bat" } else { "sh install.sh" };
            (format!("git pull --ff-only && {script} --AutoInstall"), dir)
        }
        None if cfg!(windows) => (
            // roda dentro do TEMP, assim o comando não precisa de aspas
            format!("curl.exe -fsSLo install.bat {INSTALL_BAT_URL} && .\\install.bat"),
            std::env::temp_dir(),
        ),
        None => (format!("curl -fsSL {INSTALL_SH_URL} | sh"), home()?),
    })
}

pub fn open_releases() -> io::Result<()> {
    let mut cmd = if cfg!(windows) {
        let mut c = Command::new("cmd");
        c.args(["/C", "start", "", RELEASES_URL]);
        c
    } else {
        let mut c = Command::new("xdg-open");
        c.arg(RELEASES_URL);
        c
    };
    cmd.spawn().map(|_| ())
}

pub fn restart(exe: &Path) -> io::Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        Err(Command::new(exe).exec()) // só retorna se falhar
    }
    #[cfg(not(unix))]
    {
        Command::new(exe).status().map(|_| ())
    }
}

fn local_version() -> String {
    if cfg!(debug_assertions) {
        if let Ok(v) = std::env::var("ARTEX_VERSION") {
            return v;
        }
    }
    VERSION_LOCAL.to_string()
}