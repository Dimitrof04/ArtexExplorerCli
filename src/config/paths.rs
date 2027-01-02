//! Onde o Config.lua fica em cada sistema.

use std::env;
use std::io;
use std::path::PathBuf;

const APP_DIR_NAME: &str = "ArtexExplorer";
const CONFIG_FILE_NAME: &str = "Config.lua";

pub(super) fn config_file() -> io::Result<PathBuf> {
    Ok(base_dir()?.join(APP_DIR_NAME).join(CONFIG_FILE_NAME))
}

fn var(name: &str) -> Option<PathBuf> {
    env::var_os(name).filter(|v| !v.is_empty()).map(PathBuf::from)
}

fn base_dir() -> io::Result<PathBuf> {
    let dir = if cfg!(target_os = "windows") {
        var("LOCALAPPDATA").or_else(|| var("USERPROFILE").map(|p| p.join("AppData").join("Local")))
    } else {
        var("XDG_CONFIG_HOME").or_else(|| var("HOME").map(|p| p.join(".config")))
    };
    dir.ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::NotFound,
            "Nao foi possivel localizar a pasta de configuracao",
        )
    })
}
