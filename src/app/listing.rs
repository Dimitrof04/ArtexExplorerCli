//! Leitura da pasta atual e tamanhos.

use std::{
    fs,
    path::{Path, PathBuf},
    time::Instant,
};

use super::{App, Entry};
use crate::lang;

#[cfg(windows)]
fn is_hidden_attr(m: &fs::Metadata) -> bool {
    use std::os::windows::fs::MetadataExt;
    m.file_attributes() & 0x2 != 0
}
#[cfg(not(windows))]
fn is_hidden_attr(_: &fs::Metadata) -> bool {
    false
}

fn count_items(p: &Path) -> Option<usize> {
    fs::read_dir(p).ok().map(|rd| rd.count())
}

impl App {
    pub(super) fn reload(&mut self, select: Option<&Path>) {
        self.cwd_mtime = fs::metadata(&self.cwd).and_then(|m| m.modified()).ok();
        self.last_refresh = Instant::now();
        let mut list: Vec<Entry> = Vec::new();

        if let Some(parent) = self.cwd.parent() {
            let pname = parent
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_else(|| parent.display().to_string());
            list.push(Entry {
                name: format!(".. ({})", pname),
                path: parent.to_path_buf(),
                is_dir: true,
                is_parent: true,
                hidden: false,
                size: None,
                items: count_items(parent),
            });
        }

        let mut rest: Vec<Entry> = Vec::new();
        match fs::read_dir(&self.cwd) {
            Ok(rd) => {
                for e in rd.flatten() {
                    let path = e.path();
                    let name = e.file_name().to_string_lossy().to_string();
                    let meta = match fs::metadata(&path).or_else(|_| fs::symlink_metadata(&path)) {
                        Ok(m) => m,
                        Err(_) => continue,
                    };
                    let hidden = name.starts_with('.') || is_hidden_attr(&meta);
                    if hidden && !self.show_hidden {
                        continue;
                    }
                    let is_dir = meta.is_dir();
                    rest.push(Entry {
                        name,
                        is_dir,
                        is_parent: false,
                        hidden,
                        size: if is_dir { None } else { Some(meta.len()) },
                        items: if is_dir { count_items(&path) } else { None },
                        path,
                    });
                }
            }
            Err(err) => self.status = lang::tf("status.error.read_dir", &[&err]),
        }
        rest.sort_by(|a, b| {
            b.is_dir
                .cmp(&a.is_dir)
                .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
        });
        list.extend(rest);
        self.entries = list;
        self.apply_sizes();

        if let Some(sel) = select {
            if let Some(i) = self.entries.iter().position(|e| e.path == sel) {
                self.selected = i;
            }
        }
        if self.selected >= self.entries.len() {
            self.selected = self.entries.len().saturating_sub(1);
        }

        // tamanhos de pasta em segundo plano (a pasta pai por último)
        let mut todo: Vec<PathBuf> = self
            .entries
            .iter()
            .filter(|e| e.is_dir && !e.is_parent && self.sizes.get(&e.path).is_none())
            .map(|e| e.path.clone())
            .collect();
        if let Some(p) = self
            .entries
            .iter()
            .find(|e| e.is_parent && self.sizes.get(&e.path).is_none())
        {
            todo.push(p.path.clone());
        }
        self.sizes.restart(todo);
    }

    pub(super) fn apply_sizes(&mut self) {
        for e in &mut self.entries {
            if e.is_dir {
                e.size = self.sizes.get(&e.path);
            }
        }
    }

    pub(super) fn invalidate_and_reload(&mut self) {
        self.sizes.clear();
        self.reload(None);
    }
}
