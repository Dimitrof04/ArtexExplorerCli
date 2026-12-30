//! Teclado: decide o que cada tecla faz em cada modo.

use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};

use crate::{
    app::{App, Mark, Mode},
    command::Comando,
    editor::EditorEvent,
    lang,
    menu::MenuResult,
    safe,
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
                KeyCode::Enter => self.run(action.with_text(buf)),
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
                    self.run(Comando::Delete(paths));
                }
                _ => self.status = lang::t("status.info.cancelled").into(),
            },

            Mode::Menu(mut m) => match m.handle_key(k) {
                MenuResult::Stay => self.mode = Mode::Menu(m),
                MenuResult::Cancel => self.status = lang::t("status.info.cancelled").into(),
                MenuResult::Choose(a) => self.run(a),
            },

            Mode::Editor(mut ed) => match ed.handle_key(k) {
                EditorEvent::Stay => self.mode = Mode::Editor(ed),
                EditorEvent::Close(msg) => {
                    self.status = msg;
                    self.run(Comando::Reload);
                }
            },
            Mode::Output(o) => {
                self.mode = Mode::Output(o); // devolve o modo antes de tratar a tecla
                self.output_key(k.code, k.modifiers.contains(KeyModifiers::CONTROL));
            }
        }
    }
    
    fn normal_key(&mut self, k: KeyEvent) {
        let comando = match k.code {
            KeyCode::Up | KeyCode::Char('w' | 'W') => Comando::Move(-1),
            KeyCode::Down | KeyCode::Char('s' | 'S') => Comando::Move(1),
            KeyCode::PageUp => Comando::Move(-10),
            KeyCode::PageDown => Comando::Move(10),
            KeyCode::Home => Comando::First,
            KeyCode::End => Comando::Last,

            KeyCode::Enter | KeyCode::Char('o' | 'O') => Comando::Open,
            KeyCode::Char('h' | 'H') => Comando::ToggleHidden,
            KeyCode::Char('p' | 'P') => Comando::ToggleShortPath,

            KeyCode::Char('n' | 'N') => Comando::AskNew,
            KeyCode::Char('r' | 'R') => Comando::AskRename,
            KeyCode::Char('g') => Comando::AskGoto,
            KeyCode::Char(':') => Comando::AskCommand,
            KeyCode::Char('/') => Comando::AskArtexCommand,
            KeyCode::Char('d') => Comando::AskDelete,
            KeyCode::Char('z') => Comando::AskArchive,

            KeyCode::Char(' ') => Comando::Mark(Mark::Select),
            KeyCode::Char('C') => Comando::Mark(Mark::Copy),
            KeyCode::Char('X') => Comando::Mark(Mark::Cut),
            KeyCode::Char('D') => Comando::Mark(Mark::Delete),
            KeyCode::Char('c') => Comando::Clipboard(Mark::Copy),
            KeyCode::Char('x') => Comando::Clipboard(Mark::Cut),
            KeyCode::Char('v' | 'V') => Comando::Paste,
            KeyCode::Esc => Comando::ClearMarks,

            KeyCode::Char('G') => Comando::OpenDisks,
            KeyCode::Char('l' | 'L') => Comando::OpenLanguages,
            KeyCode::Char('u' | 'U') => Comando::OpenUpdate,
            _ => return,
        };
        self.run(comando);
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
            self.run(Comando::Reload);
        }
    }
}