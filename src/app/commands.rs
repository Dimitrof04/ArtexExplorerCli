//! Execução dos comandos (Comando) e prompts.

use std::fs;

use super::{App, Mark, Mode};
use crate::{
    archive,
    command::Comando,
    editor::Editor,
    fsops,
    input::LineInput,
    lang, menu, open,
    shell::Output,
    term, update,
};

impl App {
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
            line: LineInput::new(&buf, &action, &self.cwd, &self.config),
            action,
        };
    }
}
