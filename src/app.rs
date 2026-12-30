//! Estado do explorador: pasta atual, lista de itens, modos e ações.

use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
    sync::mpsc::{self, Receiver, Sender},
    thread,
    time::{Duration, Instant, SystemTime},
};

use crate::{
    archive,
    command::Comando,
    config::{Config, DEFAULT_CONFIG},
    editor::Editor,
    fsops, lang,
    menu::{self, Menu},
    open, safe,
    sizes::Sizes,
    term, update,
};

use crate::shell::Output;
// use crossterm::event::KeyCode;

#[derive(Clone, Copy, PartialEq)]
pub enum Mark {
    Select, // *
    Copy,   // C
    Cut,    // X
    Delete, // D
}

#[derive(Clone)]
pub struct Entry {
    pub name: String,
    pub path: PathBuf,
    pub is_dir: bool,
    pub is_parent: bool,
    pub hidden: bool,
    pub size: Option<u64>,
    pub items: Option<usize>,
}

pub enum Mode {
    Normal,
    Input {
        prompt: String,
        buf: String,
        action: Comando,
    },
    Confirm {
        text: String,
        paths: Vec<PathBuf>,
    },
    Menu(Menu),
    Editor(Box<Editor>),
    Output(Box<Output>),
}

pub struct App {
    pub cwd: PathBuf,
    pub entries: Vec<Entry>,
    pub selected: usize,
    pub scroll: usize,
    pub show_hidden: bool,
    pub short_path: bool,
    pub mode: Mode,
    pub status: String,
    pub sizes: Sizes,
    pub config: Config,
    pub dps: u32,
    pub quit: bool,
    pub marked: Vec<(PathBuf, Mark)>,
    pub restart: bool,
    pub updating: bool,                                     // false
    pub update_rx: Option<std::sync::mpsc::Receiver<bool>>, // Some(update::check_in_background())
    busy: bool,
    last_refresh: Instant,
    cwd_mtime: Option<SystemTime>,
    job_tx: Sender<String>,
    job_rx: Receiver<String>,
}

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
    pub fn new(cwd: PathBuf) -> Self {
        let (job_tx, job_rx) = mpsc::channel();
        let (config, config_err) = match Config::init() {
            Ok(c) => (c, None),
            Err(e) => (
                Config::with_default("", DEFAULT_CONFIG),
                Some(e.to_string()),
            ),
        };
        // General.Language: nome do arquivo em src/languages (ptbr, enus, ...).
        // Se o arquivo não existir ou tiver erro, cai para ptbr e mostra o aviso no status.
        let lang_warn = lang::init(
            &config
                .get_or("General", "Language", lang::DEFAULT_LANG)
                .to_string(),
        );
        let init_status = match (config_err, lang_warn) {
            (Some(e), _) => lang::tf("status.error.config_fallback", &[&e]),
            (None, Some(w)) => w,
            (None, None) => String::new(),
        };
        // General.ClosePath: 1/true = já começa com o caminho encurtado (short_path).
        // Só vale na inicialização; o que for alternado depois não é salvo no config.
        let short_path = matches!(
            config
                .get_or("General", "ClosePath", "0")
                .trim()
                .to_ascii_lowercase()
                .as_str(),
            "1" | "true"
        );
        let mut app = App {
            cwd,
            entries: Vec::new(),
            selected: 0,
            scroll: 0,
            show_hidden: false,
            short_path,
            mode: Mode::Normal,
            status: init_status,
            sizes: Sizes::new(),
            config,
            dps: 0,
            quit: false, // false
            marked: Vec::new(),
            restart: false,
            updating: false,                                // false
            update_rx: Some(update::check_in_background()), // Some(update::check_in_background())
            busy: false,
            last_refresh: Instant::now(),
            cwd_mtime: None,
            job_tx,
            job_rx,
        };
        app.reload(None);
        app
    }

    fn reload(&mut self, select: Option<&Path>) {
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

    fn apply_sizes(&mut self) {
        for e in &mut self.entries {
            if e.is_dir {
                e.size = self.sizes.get(&e.path);
            }
        }
    }

    fn invalidate_and_reload(&mut self) {
        self.sizes.clear();
        self.reload(None);
    }

    /// Chamado a cada volta do loop. true = precisa redesenhar.
    pub fn poll(&mut self) -> bool {
        let mut changed = false;
        if self.sizes.poll() {
            self.apply_sizes();
            changed = true;
        }
        while let Ok(msg) = self.job_rx.try_recv() {
            self.busy = false;
            self.status = msg;
            self.invalidate_and_reload();
            changed = true;
        }
        let refresh_ms = self
            .config
            .get_as::<u64>("General", "AutoRefresh")
            .unwrap_or(500);
        if refresh_ms > 0
            && matches!(self.mode, Mode::Normal)
            && !self.busy
            && self.last_refresh.elapsed() >= Duration::from_millis(refresh_ms)
        {
            self.last_refresh = Instant::now();
            let current_mtime = fs::metadata(&self.cwd).and_then(|m| m.modified()).ok();
            if current_mtime != self.cwd_mtime {
                let keep = self.current().map(|e| e.path.clone());
                self.reload(keep.as_deref());
                changed = true;
            }
        }
        if let Mode::Output(o) = &mut self.mode {
            if o.poll() {
                changed = true;
            }
        }
        if self.updating {
            let result = match &mut self.mode {
                Mode::Output(o) => o.finished(),
                _ => None,
            };
            if let Some(ok) = result {
                self.updating = false;
                if ok {
                    self.run(Comando::OpenUpdateDone);
                }
            }
        }
        if let Some(rx) = &self.update_rx
            && let Ok(true) = rx.try_recv()
        {
            self.status = lang::t("menu.UpdAvailable").into();
        }
        changed
    }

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

    // ------------------------------------------------------------ abrir

    fn open_current(&mut self) {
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

    pub fn mark_of(&self, path: &Path) -> Option<Mark> {
        self.marked.iter().find(|(p, _)| p == path).map(|(_, m)| *m)
    }

    fn set_mark(&mut self, path: PathBuf, mark: Mark) {
        // *, C, X e D não se misturam: ao trocar de tipo, limpa o anterior
        self.marked.retain(|(_, m)| *m == mark);
        match self.marked.iter_mut().find(|(p, _)| *p == path) {
            Some(item) => item.1 = mark,
            None => self.marked.push((path, mark)),
        }
    }

    /// Espaço / Shift+C / X / D: marca o item do cursor; repetir a mesma tecla desmarca.
    fn toggle_mark(&mut self, mark: Mark) {
        let Some(path) = self.current().map(|e| e.path.clone()) else {
            return;
        };
        if self.mark_of(&path) == Some(mark) {
            self.marked.retain(|(p, _)| *p != path);
        } else {
            self.set_mark(path, mark);
        }
    }

    /// Itens marcados com `*` ou com `kind`; se não houver nenhum, o item sob o cursor.
    pub fn targets(&self, kind: Mark) -> Vec<PathBuf> {
        let list: Vec<PathBuf> = self
            .marked
            .iter()
            .filter(|(_, m)| *m == Mark::Select || *m == kind)
            .map(|(p, _)| p.clone())
            .collect();
        if !list.is_empty() {
            return list;
        }
        self.current().map(|e| e.path.clone()).into_iter().collect()
    }

    /// C / X: a seleção `*` vira `C` ou `X` (pronta para colar).
    fn to_clipboard(&mut self, kind: Mark) {
        for path in self.targets(kind) {
            self.set_mark(path, kind);
        }
    }

    // ------------------------------------------------------------ comandos

    /// Porta de entrada única: teclas, menus, prompts e confirmações passam por aqui.
    pub fn run(&mut self, comando: Comando) {
        match comando {
            // ---- navegação e seleção
            Comando::Move(delta) => {
                let last = self.entries.len().saturating_sub(1);
                self.selected = self.selected.saturating_add_signed(delta).min(last);
            }
            Comando::First => self.selected = 0,
            Comando::Last => self.selected = self.entries.len().saturating_sub(1),
            Comando::ToggleHidden => {
                self.show_hidden = !self.show_hidden;
                let sel = self.entries.get(self.selected).map(|e| e.path.clone());
                self.reload(sel.as_deref());
                self.status = if self.show_hidden {
                    lang::t("status.info.hidden_shown").into()
                } else {
                    lang::t("status.info.hidden_hidden").into()
                };
            }
            Comando::ToggleShortPath => self.short_path = !self.short_path,
            Comando::ClearMarks => self.marked.clear(),
            Comando::Open => self.open_current(),
            Comando::GotoDir(path) => self.goto_dir(&path),
            Comando::Reload => self.invalidate_and_reload(),
            Comando::Mark(mark) => self.toggle_mark(mark),
            Comando::Clipboard(kind) => self.to_clipboard(kind),

            // ---- arquivos
            Comando::Paste => self.paste(),
            Comando::Delete(paths) => self.do_delete(paths),
            Comando::Rename(path, text) => match fsops::rename_in_place(&path, &text) {
                Ok(dest) => {
                    for (p, _) in &mut self.marked {
                        if *p == path {
                            *p = dest.clone();
                        }
                    }
                    self.sizes.clear();
                    self.reload(Some(&dest));
                    self.status = lang::t("status.ok.renamed").into();
                }
                Err(e) => self.status = lang::tf("status.error.generic", &[&e]),
            },
            Comando::New(text) => match fsops::create_new(&self.cwd, &text) {
                Ok(p) => {
                    self.reload(Some(&p));
                    let shown = self.entries.iter().any(|e| e.path == p);
                    self.status = if shown {
                        lang::t("status.ok.created").into()
                    } else {
                        lang::t("status.ok.created_hidden").into()
                    };
                }
                Err(e) => self.status = lang::tf("status.error.generic", &[&e]),
            },
            Comando::RunCommand(text) => {
                let cmd = text.trim().to_string();
                if cmd.is_empty() {
                    return;
                }
                match Output::start(&cmd, &self.cwd) {
                    Ok(o) => self.mode = Mode::Output(Box::new(o)),
                    Err(e) => self.status = lang::tf("status.error.run", &[&e]),
                }
            }
            Comando::ExecuteCommand(text) => match Comando::parse(&text) {
                Some(comando) => self.run(comando),
                None => self.status = format!("comando desconhecido: {text}"),
            },
            // ---- prompts e confirmações
            Comando::AskNew => {
                self.ask("prompt.new", String::new(), Comando::New(String::new()));
            }
            Comando::AskRename => {
                if let Some(e) = self.current() {
                    let (name, path) = (e.name.clone(), e.path.clone());
                    let action = Comando::Rename(path, String::new());
                    self.ask("prompt.rename", name, action);
                }
            }
            Comando::AskGoto => {
                let cwd = self.cwd.to_string_lossy().into_owned();
                self.ask("prompt.goto", cwd, Comando::GotoDir(String::new()));
            }
            Comando::AskCommand => {
                let action = Comando::RunCommand(String::new());
                self.ask("prompt.run", String::new(), action);
            }
            Comando::AskDelete => {
                let paths = self.targets(Mark::Delete);
                if !paths.is_empty() {
                    let text = format!("{}", paths.len()); // use o seu texto de confirmação
                    self.mode = Mode::Confirm { text, paths };
                }
            }
            Comando::AskArchive => {
                let paths = self.targets(Mark::Select);
                if !paths.is_empty() {
                    self.mode = Mode::Menu(menu::archive_menu(paths, &self.cwd));
                }
            }
            Comando::AskArtexCommand => {
                let action = Comando::ExecuteCommand(String::new().to_lowercase());
                self.ask("prompt.Artexcomand", String::new().to_lowercase(), action);
            }
            // ---- menus
            Comando::OpenDisks => {
                self.mode = Mode::Menu(menu::open_menu_disk(&self.config));
            }
            Comando::OpenLanguages => self.mode = Mode::Menu(menu::language_menu()),
            Comando::OpenUpdate => self.mode = Mode::Menu(menu::update_menu()),
            Comando::OpenUpdateDone => self.mode = Mode::Menu(menu::finish_update_menu()),

            // ---- opções escolhidas nos menus
            Comando::SetLang(id) => {
                // troca na hora: a tela lê os textos a cada redesenho
                self.status = match lang::set(&id) {
                    Ok(label) => lang::tf("status.ok.language_changed", &[&label, &id]),
                    Err(e) => lang::tf("status.error.language", &[&e]),
                };
            }
            Comando::System(p) => {
                self.status = match open::system(&p) {
                    Ok(_) => lang::t("status.ok.opening_default").into(),
                    Err(e) => lang::tf("status.error.open_failed", &[&e]),
                };
            }
            Comando::Nano(p) => {
                self.status = match term::suspend(|| open::nano(&p)) {
                    Ok(Ok(_)) => lang::t("status.ok.nano_closed").into(),
                    Ok(Err(e)) => lang::tf("status.error.nano", &[&e]),
                    Err(e) => lang::tf("status.error.terminal", &[&e]),
                };
                self.invalidate_and_reload();
            }
            Comando::Native(p, readonly) => match Editor::open(&p, readonly) {
                Ok(ed) => self.mode = Mode::Editor(Box::new(ed)),
                Err(e) => self.status = lang::tf("status.error.editor", &[&e]),
            },
            Comando::Run(p) => {
                if open::is_gui_exe(&p) {
                    self.status = match open::run_detached(&p) {
                        Ok(_) => lang::t("status.ok.program_started").into(),
                        Err(e) => lang::tf("status.error.run", &[&e]),
                    };
                } else {
                    self.status = match term::suspend(|| open::run_console(&p)) {
                        Ok(m) => m,
                        Err(e) => lang::tf("status.error.terminal", &[&e]),
                    };
                    self.invalidate_and_reload();
                }
            }
            Comando::Pack(paths, dest, kind) => {
                if !self.busy {
                    self.marked.retain(|(_, m)| *m != Mark::Select);
                }
                let label = lang::tf("status.info.packing", &[&kind.ext()]);
                self.start_job(label, move || {
                    archive::pack(&paths, &dest, kind)
                        .map(|out| {
                            let n = out
                                .file_name()
                                .map(|n| n.to_string_lossy().to_string())
                                .unwrap_or_default();
                            let sz = fs::metadata(&out).map(|m| m.len()).unwrap_or(0);
                            lang::tf("status.ok.packed", &[&n, &crate::util::fmt_size(sz)])
                        })
                        .map_err(|e| e.to_string())
                });
            }
            Comando::Unpack(p) => {
                self.start_job(lang::t("status.info.unpacking").into(), move || {
                    archive::unpack(&p)
                        .map(|out| {
                            let n = out
                                .file_name()
                                .map(|n| n.to_string_lossy().to_string())
                                .unwrap_or_default();
                            lang::tf("status.ok.unpacked", &[&n])
                        })
                        .map_err(|e| e.to_string())
                });
            }
            Comando::UpdInstall => {
                let Some((cmd, dir)) = update::install_command() else {
                    return;
                };
                match Output::start(&cmd, &dir) {
                    Ok(o) => {
                        self.mode = Mode::Output(Box::new(o));
                        self.updating = true; // campo novo no App (começa false)
                    }
                    Err(e) => self.status = lang::tf("status.error.run", &[&e]),
                }
            }
            Comando::UpdDowload => {
                if let Err(e) = update::open_releases() {
                    self.status = e.to_string();
                }
            }
            Comando::UpdRestart => {
                self.restart = true;
                self.quit = true;
            }
            Comando::CloseMenu => {
                self.restart = false;
                self.mode = Mode::Normal;
            }
        }
    }

    fn ask(&mut self, prompt_key: &'static str, buf: String, action: Comando) {
        self.mode = Mode::Input {
            prompt: lang::t(prompt_key).into(),
            buf,
            action,
        };
    }

    fn goto_dir(&mut self, raw: &str) {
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
            // opcional: resolve "..", "." e symlinks
            self.cwd = new_path;
            self.scroll = 0;
            self.reload(None);
            self.status.clear();
        } else {
            self.status = lang::t("status.error.not_a_folder").into();
        }
    }

    /// Roda uma tarefa demorada em outra thread; o resultado volta em `poll`.
    fn start_job(
        &mut self,
        label: String,
        f: impl FnOnce() -> Result<String, String> + Send + 'static,
    ) {
        if self.busy {
            self.status = lang::t("status.info.busy").into();
            return;
        }
        self.busy = true;
        self.status = lang::tf("status.info.working", &[&label]);
        let tx = self.job_tx.clone();
        thread::spawn(move || {
            let msg = match safe::run("empacotar", f) {
                Ok(Ok(m)) => m,
                Ok(Err(e)) => lang::tf("status.error.generic", &[&e]),
                Err(e) => e,
            };
            let _ = tx.send(msg);
        });
    }

    // ------------------------------------------------- operações de arquivo

    fn do_delete(&mut self, paths: Vec<PathBuf>) {
        let mut ok = 0;
        let mut erros = Vec::new();
        for p in &paths {
            match fsops::remove_any(p) {
                Ok(_) => ok += 1,
                Err(e) => erros.push(format!("{}: {}", p.display(), e)),
            }
        }

        // tira das listas o que não existe mais (inclusive o que estava dentro de pasta apagada)
        self.marked.retain(|(p, _)| fs::symlink_metadata(p).is_ok());

        self.status = if erros.is_empty() {
            lang::tf("status.ok.deleted", &[&ok])
        } else {
            lang::tf(
                "status.error.deleted_with_errors",
                &[&ok, &erros.len(), &erros[0]],
            )
        };
        self.invalidate_and_reload();
    }

    fn paste(&mut self) {
        let items: Vec<(PathBuf, Mark)> = self
            .marked
            .iter()
            .filter(|(_, m)| matches!(m, Mark::Copy | Mark::Cut))
            .cloned()
            .collect();
        if items.is_empty() {
            self.status = lang::t("status.info.nothing_to_paste").into();
            return;
        }
        let dest = self.cwd.clone();
        let (mut copied, mut moved, mut errs) = (0, 0, Vec::new());
        for (src, mark) in items {
            let res = if mark == Mark::Cut {
                fsops::move_into(&src, &dest).map(|_| moved += 1)
            } else {
                fsops::copy_into(&src, &dest).map(|_| copied += 1)
            };
            if let Err(e) = res {
                errs.push(format!("{}: {}", src.display(), e));
            }
        }
        // o que foi movido (ou não existe mais) sai da lista; o C fica para colar de novo
        self.marked.retain(|(p, _)| fs::symlink_metadata(p).is_ok());
        self.invalidate_and_reload();
        self.status = if errs.is_empty() {
            lang::tf("status.ok.pasted", &[&copied, &moved])
        } else {
            lang::tf(
                "status.error.pasted_with_errors",
                &[&copied, &moved, &errs[0]],
            )
        };
    }
}
