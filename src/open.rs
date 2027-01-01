//! Abrir / executar arquivos fora do explorador (programa padrão, nano, executáveis).

use std::{
    fs::{self, File},
    io::{self, Read, Seek, SeekFrom},
    path::{Path, PathBuf},
    process::{Command, ExitStatus, Stdio},
    env
};

use crate::{term, util};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Editor {
    Vim,
    Neovim,
    VsCode,
    VsCodium,
}

impl Editor {
    pub const ALL: [Editor; 4] = [
        Editor::Vim,
        Editor::Neovim,
        Editor::VsCode,
        Editor::VsCodium,
    ];

    /// Nomes possíveis do executável. No Windows, o code/codium são .cmd.
    fn bins(self) -> &'static [&'static str] {
        if cfg!(windows) {
            match self {
                Editor::Vim => &["vim.exe", "vim.bat"],
                Editor::Neovim => &["nvim.exe"],
                Editor::VsCode => &["code.cmd", "code.exe"],
                Editor::VsCodium => &["codium.cmd", "codium.exe"],
            }
        } else {
            match self {
                Editor::Vim => &["vim"],
                Editor::Neovim => &["nvim"],
                Editor::VsCode => &["code"],
                Editor::VsCodium => &["codium", "vscodium"],
            }
        }
    }

    fn find(self) -> Option<PathBuf> {
        let path = env::var_os("PATH")?;
        env::split_paths(&path)
            .flat_map(|dir| self.bins().iter().map(move |b| dir.join(b)))
            .find(|p| p.is_file())
    }

    pub fn available(self) -> bool {
        self.find().is_some()
    }

    /// Roda dentro do terminal (true) ou abre janela própria (false).
    fn in_terminal(self) -> bool {
        matches!(self, Editor::Vim | Editor::Neovim)
    }

    pub fn lang_key(self) -> &'static str {
        match self {
            Editor::Vim => "menu.open_vim",
            Editor::Neovim => "menu.open_nvim",
            Editor::VsCode => "menu.open_vscode",
            Editor::VsCodium => "menu.open_vscodium",
        }
    }
}

/// Chame dentro de `term::suspend`, igual ao nano.
pub fn editor(p: &Path, ed: Editor) -> io::Result<()> {
    let bin = ed
        .find()
        .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "editor não encontrado no PATH"))?;
    let mut c = Command::new(bin);
    c.arg(p);
    if ed.in_terminal() {
        c.status().map(|_| ())
    } else {
        c.stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map(|_| ())
    }
}

fn ext_of(p: &Path) -> String {
    p.extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .unwrap_or_default()
}

pub fn nano_available() -> bool {
    util::find_in_path("nano").is_some()
}

/// Dá para "executar" esse arquivo?
pub fn is_runnable(path: &Path) -> bool {
    let ext = ext_of(path);
    #[cfg(windows)]
    {
        matches!(
            ext.as_str(),
            "exe" | "com" | "bat" | "cmd" | "py" | "ps1" | "jar"
        )
    }
    #[cfg(not(windows))]
    {
        use std::os::unix::fs::PermissionsExt;
        if matches!(ext.as_str(), "py" | "sh" | "jar" | "exe") {
            return true;
        }
        fs::metadata(path)
            .map(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
            .unwrap_or(false)
    }
}

// ------------------------------------------------------------ programa padrão

fn opener(p: &Path) -> Command {
    #[cfg(target_os = "windows")]
    {
        let mut c = Command::new("cmd");
        c.args(["/C", "start", ""]).arg(p);
        c
    }
    #[cfg(target_os = "macos")]
    {
        let mut c = Command::new("open");
        c.arg(p);
        c
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let mut c = Command::new("xdg-open");
        c.arg(p);
        c
    }
}

pub fn system(p: &Path) -> io::Result<()> {
    opener(p)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map(|_| ())
}

// ------------------------------------------------------------------ nano

/// Chame dentro de `term::suspend`.
pub fn nano(p: &Path) -> io::Result<()> {
    let n = util::find_in_path("nano")
        .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "nano não encontrado no PATH"))?;
    Command::new(n).arg(p).status().map(|_| ())
}

// ------------------------------------------------------------- executar

/// .exe do Windows com subsistema GUI (janela)? Esses são iniciados sem esperar.
pub fn is_gui_exe(path: &Path) -> bool {
    if ext_of(path) != "exe" {
        return false;
    }
    (|| -> Option<bool> {
        let mut f = File::open(path).ok()?;
        let mut dos = [0u8; 64];
        f.read_exact(&mut dos).ok()?;
        if &dos[0..2] != b"MZ" {
            return None;
        }
        let off = u32::from_le_bytes(dos[60..64].try_into().ok()?) as u64;
        f.seek(SeekFrom::Start(off)).ok()?;
        let mut hdr = [0u8; 24 + 70];
        f.read_exact(&mut hdr).ok()?;
        if &hdr[0..4] != b"PE\0\0" {
            return None;
        }
        let sub = u16::from_le_bytes([hdr[24 + 68], hdr[24 + 69]]);
        Some(sub == 2)
    })()
    .unwrap_or(false)
}

pub fn run_detached(path: &Path) -> io::Result<()> {
    let dir = parent_dir(path);
    let mut c = if ext_of(path) == "exe" {
        exe_command(path)
    } else {
        Command::new(path)
    };
    // sem isso, os logs do wine bagunçam a tela
    c.current_dir(dir)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map(|_| ())
}

fn parent_dir(path: &Path) -> PathBuf {
    path.parent()
        .map(Path::to_path_buf)
        .unwrap_or_else(|| PathBuf::from("."))
}

/// Comando para um .exe: direto no Windows, via wine nos outros.
fn exe_command(path: &Path) -> Command {
    if cfg!(windows) {
        Command::new(path)
    } else {
        let mut c = Command::new("wine");
        c.arg(path);
        c
    }
}

fn launch(path: &Path) -> io::Result<ExitStatus> {
    let dir = parent_dir(path);
    match ext_of(path).as_str() {
        "py" => {
            let cands: &[&str] = if cfg!(windows) {
                &["python", "py", "python3"]
            } else {
                &["python3", "python"]
            };
            for c in cands {
                match Command::new(c).arg(path).current_dir(&dir).status() {
                    Ok(s) => return Ok(s),
                    Err(e) if e.kind() == io::ErrorKind::NotFound => continue,
                    Err(e) => return Err(e),
                }
            }
            Err(io::Error::new(
                io::ErrorKind::NotFound,
                "python não encontrado no PATH",
            ))
        }
        "sh" => Command::new("sh").arg(path).current_dir(&dir).status(),
        "jar" => Command::new("java")
            .arg("-jar")
            .arg(path)
            .current_dir(&dir)
            .status(),
        "ps1" => Command::new("powershell")
            .args(["-ExecutionPolicy", "Bypass", "-File"])
            .arg(path)
            .current_dir(&dir)
            .status(),
        "exe" => exe_command(path).current_dir(&dir).status().map_err(|e| {
            if !cfg!(windows) && e.kind() == io::ErrorKind::NotFound {
                io::Error::new(e.kind(), "wine não encontrado no PATH")
            } else {
                e
            }
        }),
        _ => Command::new(path).current_dir(&dir).status(),
    }
}

/// Executa no próprio terminal e espera Enter. Chame dentro de `term::suspend`.
pub fn run_console(path: &Path) -> String {
    println!("\n> executando {}\n", path.display());
    let msg = match launch(path) {
        Ok(s) => format!("terminou: {}", s),
        Err(e) => format!("erro: {}", e),
    };
    println!("\n[{}] — pressione Enter para voltar", msg);
    term::pause();
    msg
}
