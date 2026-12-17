//! Menus de escolha (abrir arquivo, empacotar) e as ações que eles disparam.
use crossterm::event::{KeyCode, KeyEvent};
use std::path::{Path, PathBuf};
use sysinfo::Disks;

use crate::{
    app::InputAction,
    archive::{self, Kind},
    config::Config,
    open, util,
};

#[derive(Clone)]
pub enum Action {
    System(PathBuf),
    Nano(PathBuf),
    Native(PathBuf, bool), // (arquivo, somente leitura?)
    Run(PathBuf),
    Pack(PathBuf, Kind),
    Unpack(PathBuf),
    Go_to_dir(PathBuf),
}

pub struct Item {
    pub label: String,
    pub action: Action,
}

pub struct Menu {
    pub title: String,
    pub items: Vec<Item>,
    pub sel: usize,
}

pub enum MenuResult {
    Stay,
    Cancel,
    Choose(Action),
}

impl Menu {
    pub fn handle_key(&mut self, k: KeyEvent) -> MenuResult {
        match k.code {
            KeyCode::Up | KeyCode::Char('w') | KeyCode::Char('W') => {
                self.sel = self.sel.saturating_sub(1);
            }
            KeyCode::Down | KeyCode::Char('s') | KeyCode::Char('S') => {
                if self.sel + 1 < self.items.len() {
                    self.sel += 1;
                }
            }
            KeyCode::Enter | KeyCode::Char('o') | KeyCode::Char('O') => {
                return MenuResult::Choose(self.items[self.sel].action.clone());
            }
            KeyCode::Esc | KeyCode::Char('q') | KeyCode::Char('Q') => return MenuResult::Cancel,
            KeyCode::Char(c) if c.is_ascii_digit() && c != '0' => {
                let idx = c as usize - '1' as usize;
                if let Some(it) = self.items.get(idx) {
                    return MenuResult::Choose(it.action.clone());
                }
            }
            _ => {}
        }
        MenuResult::Stay
    }
}

fn name_of(p: &Path) -> String {
    p.file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_default()
}

/// Menu do Enter/O em um arquivo.
pub fn open_menu_file(cfg: &Config, path: &Path) -> Menu {
    let p = path.to_path_buf();
    let mut items = Vec::new();
    let mut add = |label: &str, action: Action| {
        items.push(Item {
            label: label.to_string(),
            action,
        })
    };
    if open::is_runnable(path) {
        add("Executar", Action::Run(p.clone()));
    }
    if archive::is_archive(path) {
        add(
            "Descompactar aqui (cria uma pasta)",
            Action::Unpack(p.clone()),
        );
    }
    add(
        "Abrir no programa padrão do sistema",
        Action::System(p.clone()),
    );
    if open::nano_available() {
        add("Abrir no nano", Action::Nano(p.clone()));
    }
    add(
        "Editor nativo — ReadOnly (só leitura)",
        Action::Native(p.clone(), true),
    );
    add(
        "Editor nativo — Write+Read (ler e editar)",
        Action::Native(p.clone(), false),
    );
    let default_sel = cfg
        .get_as::<usize>("General", "DefaultOpen")
        .unwrap_or(0)
        .min(items.len().saturating_sub(1));
    Menu {
        title: format!("Abrir \"{}\"", name_of(path)),
        items,
        sel: default_sel,
    }
}

pub fn open_menu_disk(cfg: &Config) -> Menu {
    let mut items = Vec::new();
    let mut add = |label: &str, action: Action| {
        items.push(Item {
            label: label.to_string(),
            action,
        });
    };

    let format_tpl = cfg.get_or("Disk", "format", "{path} {label} {free}/{total}");
    let max_float = cfg.get_as::<usize>("General", "Maxfloat").unwrap_or(2);
    let mode = cfg.get_or("General", "Mode", "sys");

    let mut partition_list: Vec<(PathBuf, String, u64, u64)> = Vec::new();

    if let Ok(disks) = Disks::new_with_refreshed_list() {
        for disk in &disks {
            let mount = disk.mount_point().to_path_buf();
            let label = disk.name().to_string_lossy().trim().to_string();
            let free = disk.available_space();
            let total = disk.total_space();
            partition_list.push((mount, label, free, total));
        }
    }

    partition_list.sort_by(|a, b| a.0.cmp(&b.0));
    partition_list.dedup_by(|a, b| a.0 == b.0);

    for (mount, label, free, total) in partition_list {
        let path_str = util::format_path_mode(&mount.display().to_string(), mode);
        let free_str = util::fmt_size_with_precision(free, max_float);
        let total_str = util::fmt_size_with_precision(total, max_float);
        let text = format_tpl
            .replace("{path}", &path_str)
            .replace("{label}", &label)
            .replace("{free}", &free_str)
            .replace("{total}", &total_str)
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        add(&text, Action::Go_to_dir(mount));
    }

    Menu {
        title: "Abrir Particao : ".into(),
        items,
        sel: 0,
    }
}
/// Menu do Z (empacotar / descompactar).
pub fn archive_menu(path: &Path) -> Menu {
    let p = path.to_path_buf();
    let mut items = Vec::new();
    if archive::is_archive(path) {
        items.push(Item {
            label: "Descompactar aqui (cria uma pasta)".into(),
            action: Action::Unpack(p.clone()),
        });
    }
    items.push(Item {
        label: "Empacotar como .zip".into(),
        action: Action::Pack(p.clone(), Kind::Zip),
    });
    items.push(Item {
        label: "Empacotar como .tar.gz".into(),
        action: Action::Pack(p.clone(), Kind::TarGz),
    });
    Menu {
        title: format!("Empacotar / descompactar \"{}\"", name_of(path)),
        items,
        sel: 0,
    }
}
pub fn go_to_dir(path: &Path) {
    InputAction::Go_to_dir(path.to_path_buf());
}
