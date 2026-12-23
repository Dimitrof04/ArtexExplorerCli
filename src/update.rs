use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::mpsc::{self, Receiver};
use std::thread;

// include_str! traz o texto do arquivo (include! tentaria compilar como Rust)
const VERSION_LOCAL: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/Version"));
const VERSION_URL: &str = "https://raw.githubusercontent.com/Dimitrof04/ArtexExplorerCli/refs/heads/main/Version";
const REPO_URL: &str = "https://github.com/Dimitrof04/ArtexExplorerCli.git";
const RELEASES_URL: &str = "https://github.com/Dimitrof04/ArtexExplorerCli/releases/latest";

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

fn run(cmd: &mut Command) -> io::Result<()> {
    let status = cmd.status()?;
    if status.success() {
        Ok(())
    } else {
        Err(io::Error::other(format!("comando falhou: {status}")))
    }
}

/// git pull (ou clone, se não existir) + script de instalação
pub fn install() -> io::Result<()> {
    let dir = match install_dir() {
        Some(dir) => {
            run(Command::new("git").args(["pull", "--ff-only"]).current_dir(&dir))?;
            dir
        }
        None => {
            let dir = home()
                .ok_or_else(|| io::Error::other("HOME não encontrado"))?
                .join("ArtexExplorerCli");
            run(Command::new("git").args(["clone", REPO_URL]).arg(&dir))?;
            dir
        }
    };
    run_script(&dir)
}

fn run_script(dir: &Path) -> io::Result<()> {
    let mut cmd = if cfg!(windows) {
        let mut c = Command::new("cmd");
        c.args(["/C", ".\\install.bat"]);
        c
    } else {
        let mut c = Command::new("bash");
        c.arg("install.sh");
        c
    };
    run(cmd.current_dir(dir))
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