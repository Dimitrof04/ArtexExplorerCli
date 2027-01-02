//! Estado do explorador: pasta atual, lista de itens, modos e ações.

mod commands;
mod file_ops;
mod jobs;
mod listing;
mod marks;
mod navigation;
mod types;

pub use types::{Entry, Mark, Mode};

use std::{
    fs,
    path::PathBuf,
    sync::mpsc::{self, Receiver, Sender},
    time::{Duration, Instant, SystemTime},
};

use crate::{
    command::Comando,
    config::{Config, DEFAULT_CONFIG},
    lang,
    sizes::Sizes,
    update,
};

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

impl App {
    pub fn new(cwd: PathBuf) -> Self {
        let (job_tx, job_rx) = mpsc::channel();
        let (mut config, config_err) = match Config::init() {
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
        let config_err = config_err.or_else(|| config.take_error());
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
}

// tyypes.rs Mark, Entry, Mod
