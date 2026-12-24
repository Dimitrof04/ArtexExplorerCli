//! Menus de escolha (abrir arquivo, empacotar) e as ações que eles disparam.
use crossterm::event::{KeyCode, KeyEvent};
use tar::EntryType::Directory;
use std::path::{Path, PathBuf};
use sysinfo::Disks;

use crate::{
    app::InputAction, archive::{self, Kind}, config::Config, lang, open, update, util,
};

#[derive(Clone)]
pub enum Action {
    System(PathBuf),
    Nano(PathBuf),
    Native(PathBuf, bool), // (arquivo, somente leitura?)
    Run(PathBuf),
    Pack(Vec<PathBuf>, PathBuf, Kind), // (itens, pasta de destino, tipo)
    Unpack(PathBuf),
    Go_to_dir(String),
    SetLang(String), // id do idioma: "ptbr", "enus", "fan:arquivo"
    UpdInstall,
    CloseMenu,
    UpdDowload,
    UpdRestart,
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
    pub fn new(title: impl Into<String>, mut items: Vec<Item>, sel: usize) -> Self {
        items.push(Item {
            label: lang::t("menu.CloseMenu").into(),
            action: Action::CloseMenu,
        });
        Self { title: title.into(), items, sel }
    }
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
        add(lang::t("menu.run"), Action::Run(p.clone()));
    }
    if archive::is_archive(path) {
        add(
            lang::t("menu.unpack"),
            Action::Unpack(p.clone()),
        );
    }
    add(
        lang::t("menu.open_system"),
        Action::System(p.clone()),
    );
    if open::nano_available() {
        add(lang::t("menu.open_nano"), Action::Nano(p.clone()));
    }
    add(
        lang::t("menu.native_ro"),
        Action::Native(p.clone(), true),
    );
    add(
        lang::t("menu.native_rw"),
        Action::Native(p.clone(), false),
    );
    let default_sel = cfg
        .get_as::<usize>("General", "DefaultOpen")
        .unwrap_or(0)
        .min(items.len().saturating_sub(1));
    Menu::new(lang::tf("menu.open_title", &[&name_of(path)]), items, default_sel)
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
        add(&text, Action::Go_to_dir(path_str));
    }

    Menu::new(lang::t("menu.disk_title"), items, 0)
}
/// Menu do Z (empacotar / descompactar). `dest` é a pasta onde o pacote será criado.
/// `paths` não pode ser vazio.
pub fn archive_menu(paths: Vec<PathBuf>, dest: &Path) -> Menu {
    let mut items = Vec::new();
    // descompactar só faz sentido com um arquivo só
    if let [p] = paths.as_slice()
        && archive::is_archive(p)
    {
        items.push(Item {
            label: lang::t("menu.unpack").into(),
            action: Action::Unpack(p.clone()),
        });
    }
    let title = match paths.as_slice() {
        [p] => name_of(p),
        _ => format!("{} *", paths.len()),
    };
    items.push(Item {
        label: lang::t("menu.pack_zip").into(),
        action: Action::Pack(paths.clone(), dest.to_path_buf(), Kind::Zip),
    });
    items.push(Item {
        label: lang::t("menu.pack_targz").into(),
        action: Action::Pack(paths, dest.to_path_buf(), Kind::TarGz),
    });
    Menu::new(lang::tf("menu.archive_title", &[&title]), items, 0)
}

pub fn update_menu() -> Menu {
    let installed = update::install_dir().is_some();
    let first = if installed { "menu.UpdGitPull" } else { "menu.Install" };
    let second = if installed { "menu.UpdDowload" } else { "menu.DowloadNewVersion" };

    let items = vec![
        Item { label: lang::t(first).into(), action: Action::UpdInstall },
        Item { label: lang::t(second).into(), action: Action::UpdDowload },
    ];
    Menu::new(lang::t("menu.UpdTitle"), items, 0)
}

pub fn finish_update_menu() -> Menu {
    let items = vec![
        Item { label: lang::t("menu.RestartProgam").into(), action: Action::UpdRestart },
    ];
    Menu::new(lang::t("menu.UpdTitle"), items, 0)
}

/// Menu do L (escolher idioma). Oficiais primeiro, depois as traduções de fãs (com "(Fan-made)").
pub fn language_menu() -> Menu {
    let list = lang::available();
    let current = lang::id();
    let sel = list.iter().position(|l| l.id == current).unwrap_or(0);
    let items: Vec<Item> = list
        .into_iter()
        .map(|l| Item {
            label: l.label,
            action: Action::SetLang(l.id),
        })
        .collect();
    let dir = lang::fan_dir()
        .map(|d| d.display().to_string())
        .unwrap_or_else(|| "?".into());
    Menu::new(lang::tf("menu.language_title", &[&dir]), items, sel)
}