//! Menus de escolha (abrir arquivo, empacotar) e as ações que eles disparam.
use crossterm::event::{KeyCode, KeyEvent};
use std::path::{Path, PathBuf};
use sysinfo::Disks;

use crate::{
    app::InputAction,
    archive::{self, Kind},
    open,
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
pub fn open_menu_file(path: &Path) -> Menu {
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
    Menu {
        title: format!("Abrir \"{}\"", name_of(path)),
        items,
        sel: 0,
    }
}

pub fn open_menu_disk() -> Menu {
    let mut items = Vec::new();
    let mut add = |label: &str, action: Action| {
        items.push(Item {
            label: label.to_string(),
            action,
        });
    };

    let mut partition_list: Vec<PathBuf> = Vec::new();

    if let Ok(disks) = Disks::new_with_refreshed_list() {
        for disk in &disks {
            partition_list.push(disk.mount_point().to_path_buf());
        }
    }

    partition_list.sort();
    partition_list.dedup();

    for (i, item) in partition_list.iter().enumerate() {
        add(
            &format!("Partição {}: {}", i + 1, item.display()),
            Action::Go_to_dir(item.clone())
        );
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
