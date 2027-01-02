//! Gerenciador do Config.lua.

mod lua;
mod migrate;
mod names;
mod paths;
mod themes;

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// Config.lua criado para quem ainda não tem um.
pub const DEFAULT_CONFIG: &str = include_str!("assents/Config.lua");

#[derive(Debug, Clone)]
pub struct Config {
    path: PathBuf,
    default_content: String,
    data: lua::Data,
    /// Data de modificação e tamanho do arquivo na última leitura.
    stamp: Option<(SystemTime, u64)>,
    /// Último erro de Lua ainda não mostrado na tela.
    error: Option<String>,
}

impl Config {
    /// Começa com os padrões da AEClib, sem ler nada do disco.
    pub fn with_default(path: impl Into<PathBuf>, default_content: impl Into<String>) -> Self {
        let default_content = default_content.into();
        let data = lua::load(&default_content, None).unwrap_or_default();
        Self {
            path: path.into(),
            default_content,
            data,
            stamp: None,
            error: None,
        }
    }

    /// Resolve o caminho do SO, cria o Config.lua se preciso e carrega.
    pub fn init() -> io::Result<Self> {
        let mut cfg = Self::with_default(paths::config_file()?, DEFAULT_CONFIG);
        cfg.loadconfig()?;
        Ok(cfg)
    }

    /// Cria o arquivo (migrando o Config.ini antigo, se houver) e carrega.
    /// Erro de Lua não é fatal: ficam os padrões e o erro sai em `take_error`.
    pub fn loadconfig(&mut self) -> io::Result<()> {
        if !self.path.exists() {
            if let Some(parent) = self.path.parent() {
                fs::create_dir_all(parent)?;
            }
            let content = match fs::read_to_string(self.path.with_extension("ini")) {
                Ok(ini) => migrate::from_ini(&self.default_content, &ini),
                Err(e) if e.kind() == io::ErrorKind::NotFound => self.default_content.clone(),
                Err(e) => return Err(e),
            };
            fs::write(&self.path, content)?;
        }
        let stamp = file_stamp(&self.path);
        let content = fs::read_to_string(&self.path)?;
        match lua::load(&content, self.path.parent()) {
            Ok(data) => self.data = data,
            Err(e) => self.error = Some(e),
        }
        self.stamp = stamp;
        Ok(())
    }

    /// Relê o Config.lua se ele mudou. `true` = a tela precisa ser atualizada.
    /// Com erro de Lua, mantém os valores atuais.
    pub fn reload_if_changed(&mut self) -> bool {
        let stamp = file_stamp(&self.path);
        if stamp.is_none() || stamp == self.stamp {
            return false;
        }
        let Ok(content) = fs::read_to_string(&self.path) else {
            return false;
        };
        // vários editores zeram o arquivo antes de gravar
        if content.trim().is_empty() {
            return false;
        }
        self.stamp = stamp;
        match lua::load(&content, self.path.parent()) {
            Ok(data) => {
                let changed = data != self.data;
                self.data = data;
                self.error = None;
                changed
            }
            Err(e) => {
                self.error = Some(e);
                true
            }
        }
    }

    pub fn take_error(&mut self) -> Option<String> {
        self.error.take()
    }

    /// Grava o tema num bloco no fim do Config.lua. Lista vazia = "Default".
    /// O resto do arquivo não é tocado.
    pub fn apply_theme(&self, theme: &[String]) -> io::Result<()> {
        let current = fs::read_to_string(&self.path)?;
        let new = themes::apply(&current, theme);
        if new != current {
            lua::load(&new, self.path.parent()).map_err(io::Error::other)?;
            fs::write(self.path.with_extension("lua.bak"), &current)?;
            fs::write(&self.path, new)?;
        }
        Ok(())
    }

    /// Valor de uma key (case-insensitive). `nil` no Lua retorna `None`.
    pub fn getconfig(&self, section: &str, key: &str) -> Option<&str> {
        let sec = section.trim().to_ascii_lowercase();
        let key = key.trim().to_ascii_lowercase();
        self.data.get(&(sec, key)).map(String::as_str)
    }

    pub fn get_or<'a>(&'a self, section: &str, key: &str, fallback: &'a str) -> &'a str {
        self.getconfig(section, key).unwrap_or(fallback)
    }

    pub fn get_as<T: std::str::FromStr>(&self, section: &str, key: &str) -> Option<T> {
        self.getconfig(section, key)?.parse().ok()
    }
}

fn file_stamp(path: &Path) -> Option<(SystemTime, u64)> {
    let meta = fs::metadata(path).ok()?;
    Some((meta.modified().ok()?, meta.len()))
}