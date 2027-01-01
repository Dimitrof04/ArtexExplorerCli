//! Execução dos comandos (Comando) e prompts.

use std::{
    collections::VecDeque,
    fs,
    path::{Path, PathBuf},
    process::Command,
};

use super::{App, Mark, Mode};
use crate::{
    archive, command::Comando, editor::Editor, fsops, input::LineInput, lang, menu, open, term,
    theme, update,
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
            Comando::Find(name) => {
                let query = name.trim().to_string();
                if query.is_empty() {
                    return;
                }
                self.mode = Mode::Menu(menu::find_scope_menu(&query));
            }
            Comando::FindIn(name, recursive) => {
                let results = find_matches(&self.cwd, &name, recursive, self.show_hidden, 100);
                if results.is_empty() {
                    self.status = lang::tf("status.info.find_none", &[&name]);
                } else {
                    self.mode = Mode::Menu(menu::find_results_menu(&name, &self.cwd, results));
                }
            }
            Comando::Reveal(path) => {
                if let Some(parent) = path.parent() {
                    self.cwd = parent.to_path_buf();
                    self.scroll = 0;
                    self.reload(Some(&path));
                    self.status.clear();
                }
            }
            Comando::PasteConflict(job, escolha) => self.run_paste(job, Some(escolha)),
            Comando::Paste => self.paste(),
            Comando::Delete(paths) => self.do_delete_cmd(paths),
            Comando::Rename(path, text) => self.do_rename(path, &text),
            Comando::New(text) => self.do_new(&text),
            Comando::RunCommand(text) => {
                let cmd = text.trim().to_string();
                if cmd.is_empty() {
                    return;
                }
                let result =
                    term::box_size(true).and_then(|size| term::Term::spawn(&cmd, &self.cwd, size));
                match result {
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
                self.ask(
                    "prompt.goto",
                    String::new(),
                    Comando::GotoDir(String::new()),
                );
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
            Comando::AskFind => {
                self.ask("prompt.find", String::new(), Comando::Find(String::new()));
            }
            // ---- menus
            Comando::OpenDisks => {
                self.mode = Mode::Menu(menu::open_menu_disk(&self.config));
            }
            Comando::OpenLanguages => self.mode = Mode::Menu(menu::language_menu()),
            Comando::OpenUpdate => self.mode = Mode::Menu(menu::update_menu()),
            Comando::OpenUpdateDone => self.mode = Mode::Menu(menu::finish_update_menu()),
            Comando::OpenThemes => self.mode = Mode::Menu(menu::theme_menu()),
            Comando::OpenThemeCategory(cat) => {
                self.mode = Mode::Menu(menu::theme_category_menu(&cat));
            }
            // ---- opções escolhidas nos menus
            Comando::SetTheme(name) => self.set_theme(&name),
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
            Comando::Editor(p, ed) => {
                let res = term::suspend(|| open::editor(&p, ed));
                if let Err(e) = res {
                    eprintln!("erro: {}", e);
                }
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
                let result =
                    term::box_size(true).and_then(|size| term::Term::spawn(&cmd, &dir, size));
                match result {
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

    fn set_theme(&mut self, name: &str) {
        let (label, lines): (&str, &[String]) = if name.eq_ignore_ascii_case("default") {
            ("Default", &[])
        } else if let Some(t) = theme::find(name) {
            (&t.name, &t.lines)
        } else {
            self.status = lang::tf("status.error.theme", &[&name]);
            return;
        };
        let all: Vec<&[String]> = theme::all().iter().map(|t| t.lines.as_slice()).collect();
        self.status = match self.config.apply_theme(lines, &all) {
            Ok(()) => lang::tf("status.ok.theme_changed", &[&label]),
            Err(e) => lang::tf("status.error.theme", &[&e]),
        };
        self.mode = Mode::Normal;
    }

    fn ask(&mut self, prompt_key: &'static str, buf: String, action: Comando) {
        self.mode = Mode::Input {
            prompt: lang::t(prompt_key).into(),
            line: LineInput::new(&buf, &action, &self.cwd, &self.config),
            action,
        };
    }
}

fn find_matches(
    root: &Path,
    query: &str,
    recursive: bool,
    show_hidden: bool,
    limit: usize,
) -> Vec<(PathBuf, bool)> {
    let needle = query.trim().to_lowercase();
    if needle.is_empty() {
        return Vec::new();
    }

    let mut results = Vec::new();
    let mut queue = VecDeque::new();
    queue.push_back(root.to_path_buf());

    while let Some(dir) = queue.pop_front() {
        let Ok(rd) = fs::read_dir(&dir) else {
            continue;
        };
        for entry in rd.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            if !show_hidden && name.starts_with('.') {
                continue;
            }
            let path = entry.path();
            let is_dir = entry.file_type().map(|t| t.is_dir()).unwrap_or(false);
            if name.to_lowercase().contains(&needle) {
                results.push((path.clone(), is_dir));
                if results.len() >= limit {
                    return results;
                }
            }
            if recursive && is_dir {
                queue.push_back(path);
            }
        }
    }

    results.sort_by(|a, b| {
        a.0.to_string_lossy()
            .to_lowercase()
            .cmp(&b.0.to_string_lossy().to_lowercase())
    });
    results
}

#[cfg(test)]
mod tests {
    use super::find_matches;
    use std::fs;

    #[test]
    fn find_matches_case_insensitive_and_scope() {
        let dir = std::env::temp_dir().join(format!("artex_find_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("sub")).unwrap();
        fs::write(dir.join("pitou_notes.MD"), "").unwrap();
        fs::write(dir.join("other.txt"), "").unwrap();
        fs::write(dir.join("sub/MyPitou.sh"), "").unwrap();

        let children_pitou = find_matches(&dir, "Pitou", false, false, 100);
        assert_eq!(children_pitou.len(), 1);
        assert!(children_pitou[0].0.ends_with("pitou_notes.MD"));

        let desc_pitou = find_matches(&dir, "Pitou", true, false, 100);
        assert_eq!(desc_pitou.len(), 2);

        let desc_md = find_matches(&dir, ".md", true, false, 100);
        assert_eq!(desc_md.len(), 1);

        let desc_sh = find_matches(&dir, ".sh", true, false, 100);
        assert_eq!(desc_sh.len(), 1);
        assert!(desc_sh[0].0.ends_with("MyPitou.sh"));

        let _ = fs::remove_dir_all(&dir);
    }
}
