//! Teclado: decide o que cada tecla faz em cada modo.

use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};

use crate::{
    app::{App, InputAction, Mark, Mode}, editor::EditorEvent, lang, menu::{self, MenuResult}, safe,
};

impl App {
    /// Retorna true para sair do programa.
    pub fn on_key(&mut self, k: KeyEvent) -> bool {
        if k.kind != KeyEventKind::Press {
            return false;
        }
        let ctrl_c = k.modifiers.contains(KeyModifiers::CONTROL)
            && matches!(k.code, KeyCode::Char('c' | 'C'));
        // Ctrl+C fecha tudo, menos dentro do editor (lá ele só fecha o editor)
        if ctrl_c && !matches!(self.mode, Mode::Editor(_) | Mode::Output(_)) {
            return true;
        }
        // Esc na tela principal sem nada marcado: sai (com marcas, só limpa)
        if k.code == KeyCode::Esc && matches!(self.mode, Mode::Normal) && self.marked.is_empty() {
            return true;
        }
        if let Err(msg) = safe::run("teclado", || self.dispatch(k)) {
            self.mode = Mode::Normal;
            self.status = msg;
        }
        false
    }

    fn dispatch(&mut self, k: KeyEvent) {
        let mode = std::mem::replace(&mut self.mode, Mode::Normal);
        match mode {
            Mode::Normal => self.normal_key(k),

            Mode::Input {
                prompt,
                mut buf,
                action,
            } => match k.code {
                KeyCode::Esc => self.status = lang::t("status.info.cancelled").into(),
                KeyCode::Enter => self.finish_input(action, buf),
                KeyCode::Backspace => {
                    buf.pop();
                    self.mode = Mode::Input {
                        prompt,
                        buf,
                        action,
                    };
                }
                KeyCode::Char(c) if !k.modifiers.contains(KeyModifiers::CONTROL) => {
                    buf.push(c);
                    self.mode = Mode::Input {
                        prompt,
                        buf,
                        action,
                    };
                }
                _ => {
                    self.mode = Mode::Input {
                        prompt,
                        buf,
                        action,
                    }
                }
            },

            Mode::Confirm { paths, .. } => match k.code {
                KeyCode::Char('y' | 'Y' | 's' | 'S') => {
                    self.do_delete(paths);
                }
                _ => self.status = lang::t("status.info.cancelled").into(),
            },

            Mode::Menu(mut m) => match m.handle_key(k) {
                MenuResult::Stay => self.mode = Mode::Menu(m),
                MenuResult::Cancel => self.status = lang::t("status.info.cancelled").into(),
                MenuResult::Choose(a) => self.run_action(a),
            },

            Mode::Editor(mut ed) => match ed.handle_key(k) {
                EditorEvent::Stay => self.mode = Mode::Editor(ed),
                EditorEvent::Close(msg) => {
                    self.status = msg;
                    self.invalidate_and_reload();
                }
            },
            Mode::Output(o) => {
                self.mode = Mode::Output(o); // devolve o modo antes de tratar a tecla
                self.output_key(k.code, k.modifiers.contains(KeyModifiers::CONTROL));
            }
        }
    }
    
    fn normal_key(&mut self, k: KeyEvent) {
        match k.code {
            KeyCode::Up | KeyCode::Char('w' | 'W') => {
                if self.selected > 0 {
                    self.selected -= 1;
                }
            }
            KeyCode::Down | KeyCode::Char('s' | 'S') => {
                if self.selected + 1 < self.entries.len() {
                    self.selected += 1;
                }
            }
            KeyCode::Home => self.selected = 0,
            KeyCode::End => self.selected = self.entries.len().saturating_sub(1),
            KeyCode::PageUp => self.selected = self.selected.saturating_sub(10),
            KeyCode::PageDown => {
                self.selected = (self.selected + 10).min(self.entries.len().saturating_sub(1))
            }

            KeyCode::Enter | KeyCode::Char('o' | 'O') => self.open_current(),

            KeyCode::Char('h' | 'H') => {
                self.show_hidden = !self.show_hidden;
                let sel = self.entries.get(self.selected).map(|e| e.path.clone());
                self.reload(sel.as_deref());
                self.status = if self.show_hidden {
                    lang::t("status.info.hidden_shown").into()
                } else {
                    lang::t("status.info.hidden_hidden").into()
                };
            }

            KeyCode::Char('p' | 'P') => {
                self.short_path = !self.short_path;
            }

            KeyCode::Char('n' | 'N') => {
                self.mode = Mode::Input {
                    prompt: lang::t("prompt.new").into(),
                    buf: String::new(),
                    action: InputAction::New,
                };
            }
            KeyCode::Char('r' | 'R') => {
                if let Some(e) = self.current() {
                    self.mode = Mode::Input {
                        prompt: lang::t("prompt.rename").into(),
                        buf: e.name.clone(),
                        action: InputAction::Rename(e.path.clone()),
                    };
                }
            }
            KeyCode::Char('g') => {
                self.mode = Mode::Input {
                    prompt: lang::t("prompt.goto").into(),
                    buf: self.cwd.to_string_lossy().into_owned(), // ou String::new()
                    action: InputAction::GotoDir,
                };
            }
            KeyCode::Char('d') => {
                let paths = self.targets(Mark::Delete);
                if !paths.is_empty() {
                    let text = format!("{}", paths.len()); // use o seu texto de confirmação
                    self.mode = Mode::Confirm { text, paths };
                }
            }
            KeyCode::Char('z') => {
                let paths = self.targets(Mark::Select);
                if !paths.is_empty() {
                    self.mode = Mode::Menu(menu::archive_menu(paths, &self.cwd));
                }
            }
            KeyCode::Char(':') => {
                self.mode = Mode::Input {
                    prompt: lang::t("prompt.run").into(),
                    buf: String::new(),
                    action: InputAction::RunCommand,
                };
            }

            KeyCode::Char(' ' | 'f' | 'F') => self.toggle_mark(Mark::Select),
            KeyCode::Char('C') => self.toggle_mark(Mark::Copy),
            KeyCode::Char('X') => self.toggle_mark(Mark::Cut),
            KeyCode::Char('D') => self.toggle_mark(Mark::Delete),
            KeyCode::Char('c') => self.to_clipboard(Mark::Copy),
            KeyCode::Char('x') => self.to_clipboard(Mark::Cut),
            KeyCode::Esc => self.marked.clear(),
            KeyCode::Char('G') => self.open_disklist(),
            KeyCode::Char('l' | 'L') => self.open_langmenu(),
            KeyCode::Char('v' | 'V') => self.paste(),
            KeyCode::Char('u' | 'U') => self.open_updmenu(),
            _ => {}
        }
    }
    pub fn output_key(&mut self, code: KeyCode, ctrl: bool) {
        let mut close = false;
        if let Mode::Output(o) = &mut self.mode {
            match code {
                KeyCode::Char('c') if ctrl => o.kill(),
                KeyCode::Esc => {
                    if o.is_running() {
                        o.kill()
                    } else {
                        close = true
                    }
                }
                KeyCode::Enter => {
                    if o.is_running() {
                        o.send_input()
                    } else {
                        close = true
                    }
                }
                KeyCode::Backspace => {
                    o.input.pop();
                }
                KeyCode::Char('q') if !o.is_running() => close = true,
                KeyCode::Char(c) if !ctrl && o.is_running() => o.input.push(c),
                KeyCode::Up => o.scroll_up(1),
                KeyCode::Down => o.scroll_down(1),
                KeyCode::PageUp => o.scroll_up(10),
                KeyCode::PageDown => o.scroll_down(10),
                KeyCode::Home => o.scroll_up(usize::MAX / 2),
                KeyCode::End => o.scroll = 0,
                _ => {}
            }
        }
        if close {
            self.mode = Mode::Normal;
            self.invalidate_and_reload();
        }
    }
}