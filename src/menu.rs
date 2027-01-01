//! Menus de escolha (abrir arquivo, empacotar) e os comandos que eles disparam.
use crossterm::event::{KeyCode, KeyEvent};
// use tar::EntryType::Directory;
use std::path::{Path, PathBuf};
use sysinfo::Disks;

use crate::{
    archive::{self, Kind},
    command::Comando,
    config::Config,
    lang, open, theme, update, util,
};

/// O que fazer quando o destino já existe.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Conflict {
    Copy,
    CopyAll,
    Replace,
    ReplaceAll,
}

/// Colagem em andamento; viaja dentro do Comando enquanto o menu está aberto.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PasteJob {
    /// (origem, é recortar?)
    pub queue: Vec<(PathBuf, bool)>,
    /// Quantidade inicial de itens selecionados para colar.
    pub total_items: usize,
    pub dest: PathBuf,
    /// Escolha "para todos", se já houve.
    pub all: Option<Conflict>,
    pub copied: usize,
    pub moved: usize,
    pub errs: Vec<String>,
}

pub struct Item {
    pub label: String,
    pub action: Comando,
}

pub struct Menu {
    pub title: String,
    pub items: Vec<Item>,
    pub sel: usize,
}

pub enum MenuResult {
    Stay,
    Cancel,
    Choose(Comando),
}

impl Menu {
    pub fn new(title: impl Into<String>, mut items: Vec<Item>, sel: usize) -> Self {
        items.push(Item {
            label: lang::t("menu.CloseMenu").into(),
            action: Comando::CloseMenu,
        });
        Self {
            title: title.into(),
            items,
            sel,
        }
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
    let mut add = |label: &str, action: Comando| {
        items.push(Item {
            label: label.to_string(),
            action,
        })
    };
    if open::is_runnable(path) {
        add(lang::t("menu.run"), Comando::Run(p.clone()));
    }
    if archive::is_archive(path) {
        add(lang::t("menu.unpack"), Comando::Unpack(p.clone()));
    }
    add(lang::t("menu.open_system"), Comando::System(p.clone()));
    if open::nano_available() {
        add(lang::t("menu.open_nano"), Comando::Nano(p.clone()));
    }
    add(lang::t("menu.native_ro"), Comando::Native(p.clone(), true));
    add(lang::t("menu.native_rw"), Comando::Native(p.clone(), false));
    for ed in open::Editor::ALL {
        if ed.available() {
            add(lang::t(ed.lang_key()), Comando::Editor(p.clone(), ed));
        }
    }
    let default_sel = cfg
        .get_as::<usize>("General", "DefaultOpen")
        .unwrap_or(0)
        .min(items.len().saturating_sub(1));
    Menu::new(
        lang::tf("menu.open_title", &[&name_of(path)]),
        items,
        default_sel,
    )
}

pub fn open_menu_disk(cfg: &Config) -> Menu {
    let mut items = Vec::new();
    let mut add = |label: &str, action: Comando| {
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
        add(&text, Comando::GotoDir(path_str));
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
            action: Comando::Unpack(p.clone()),
        });
    }
    let title = match paths.as_slice() {
        [p] => name_of(p),
        _ => format!("{} *", paths.len()),
    };
    items.push(Item {
        label: lang::t("menu.pack_zip").into(),
        action: Comando::Pack(paths.clone(), dest.to_path_buf(), Kind::Zip),
    });
    items.push(Item {
        label: lang::t("menu.pack_targz").into(),
        action: Comando::Pack(paths, dest.to_path_buf(), Kind::TarGz),
    });
    Menu::new(lang::tf("menu.archive_title", &[&title]), items, 0)
}

pub fn update_menu() -> Menu {
    let installed = update::install_dir().is_some();
    let first = if installed {
        "menu.UpdGitPull"
    } else {
        "menu.Install"
    };
    let second = if installed {
        "menu.UpdDowload"
    } else {
        "menu.DowloadNewVersion"
    };

    let items = vec![
        Item {
            label: lang::t(first).into(),
            action: Comando::UpdInstall,
        },
        Item {
            label: lang::t(second).into(),
            action: Comando::UpdDowload,
        },
    ];
    Menu::new(lang::t("menu.UpdTitle"), items, 0)
}

pub fn finish_update_menu() -> Menu {
    let items = vec![Item {
        label: lang::t("menu.RestartProgam").into(),
        action: Comando::UpdRestart,
    }];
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
            action: Comando::SetLang(l.id),
        })
        .collect();
    let dir = lang::fan_dir()
        .map(|d| d.display().to_string())
        .unwrap_or_else(|| "?".into());
    Menu::new(lang::tf("menu.language_title", &[&dir]), items, sel)
}

/// Menu de temas: Default + uma entrada por categoria do themes.jsonc.
pub fn theme_menu() -> Menu {
    let mut items = vec![Item {
        label: "Default".into(),
        action: Comando::SetTheme("Default".into()),
    }];
    items.extend(theme::categories().into_iter().map(|c| Item {
        label: format!("{c} >"),
        action: Comando::OpenThemeCategory(c.to_string()),
    }));
    Menu::new(lang::t("menu.theme_title"), items, 0)
}

pub fn theme_category_menu(category: &str) -> Menu {
    let items = theme::all()
        .iter()
        .filter(|t| t.category == category)
        .map(|t| Item {
            label: t.name.clone(),
            action: Comando::SetTheme(t.name.clone()),
        })
        .collect();
    Menu::new(category, items, 0)
}

pub fn find_scope_menu(query: &str) -> Menu {
    let items = vec![
        Item {
            label: lang::t("menu.find_children").into(),
            action: Comando::FindIn(query.to_string(), false),
        },
        Item {
            label: lang::t("menu.find_descendants").into(),
            action: Comando::FindIn(query.to_string(), true),
        },
    ];
    Menu::new(lang::tf("menu.find_scope_title", &[&query]), items, 0)
}

pub fn find_results_menu(query: &str, root: &Path, results: Vec<(PathBuf, bool)>) -> Menu {
    let count = results.len().to_string();
    let items = results
        .into_iter()
        .map(|(path, is_dir)| {
            let rel = path.strip_prefix(root).unwrap_or(&path);
            let mut label = rel.display().to_string();
            if is_dir {
                label.push('/');
            }
            Item {
                label,
                action: Comando::Reveal(path),
            }
        })
        .collect();
    Menu::new(
        lang::tf("menu.find_results_title", &[&query, &count]),
        items,
        0,
    )
}

/// Menu do V quando já existe um item com o mesmo nome no destino.
pub fn paste_conflict_menu(name: &str, job: PasteJob) -> Menu {
    let mut choices = vec![("menu.paste_copy", Conflict::Copy)];
    if job.total_items > 1 {
        choices.push(("menu.paste_copy_all", Conflict::CopyAll));
    }
    choices.push(("menu.paste_replace", Conflict::Replace));
    if job.total_items > 1 {
        choices.push(("menu.paste_replace_all", Conflict::ReplaceAll));
    }
    let items = choices
        .into_iter()
        .map(|(key, choice)| Item {
            label: lang::t(key).into(),
            action: Comando::PasteConflict(job.clone(), choice),
        })
        .collect();
    Menu::new(lang::tf("menu.paste_title", &[&name]), items, 0)
}
