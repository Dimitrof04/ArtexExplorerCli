//! Cursor, abrir itens e ir para uma pasta.

use std::{fs, path::PathBuf};

use super::{App, Entry, Mode};
use crate::{lang, menu, util};

impl App {
    pub fn current(&self) -> Option<&Entry> {
        self.entries.get(self.selected).filter(|e| !e.is_parent)
    }

    /// (posição, total) para mostrar "1/40". O ".." não conta no total.
    pub fn position(&self) -> (usize, usize) {
        let off = self.entries.first().map_or(0, |e| e.is_parent as usize);
        let total = self.entries.len().saturating_sub(off);
        let pos = if self.selected < off {
            0
        } else {
            self.selected - off + 1
        };
        (pos, total)
    }

    pub(super) fn open_current(&mut self) {
        let Some(e) = self.entries.get(self.selected).cloned() else {
            return;
        };
        if e.is_dir {
            if let Err(err) = fs::read_dir(&e.path) {
                self.status = lang::tf("status.error.no_access", &[&err]);
                return;
            }
            let prev = std::mem::replace(&mut self.cwd, e.path.clone());
            self.scroll = 0;
            if e.is_parent {
                self.reload(Some(&prev));
            } else {
                self.selected = 0;
                self.reload(None);
            }
            self.status.clear();
        } else {
            self.mode = Mode::Menu(menu::open_menu_file(&self.config, &e.path));
        }
    }

    pub(super) fn goto_dir(&mut self, raw: &str) {
        let raw = raw.trim();

        let home = || {
            std::env::var_os("HOME")
                .or_else(|| std::env::var_os("USERPROFILE"))
                .map(PathBuf::from)
        };

        let new_path = if raw == "~" {
            home().unwrap_or_else(|| self.cwd.clone())
        } else if let Some(rest) = raw.strip_prefix("~/").or_else(|| raw.strip_prefix("~\\")) {
            home()
                .map(|h| h.join(rest))
                .unwrap_or_else(|| self.cwd.clone())
        } else {
            let candidate = PathBuf::from(raw);
            if candidate.is_absolute() {
                candidate
            } else {
                self.cwd.join(candidate)
            }
        };

        if new_path.is_dir() {
            // Guarda o destino em forma absoluta e normalizada para a barra
            // não carregar componentes relativos do caminho digitado.
            self.cwd = fs::canonicalize(&new_path)
                .map(util::clean_path)
                .unwrap_or(new_path);
            self.scroll = 0;
            self.reload(None);
            self.status.clear();
        } else {
            self.status = lang::t("status.error.not_a_folder").into();
        }
    }
}
