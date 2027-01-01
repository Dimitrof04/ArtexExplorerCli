//! Teclado: decide o que cada tecla faz em cada modo.

use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};

use crate::{
    app::{App, Mark, Mode},
    command::Comando,
    editor::EditorEvent,
    input::LineEvent,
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
                mut line,
                action,
            } => match line.handle_key(k) {
                LineEvent::Stay => {
                    self.mode = Mode::Input {
                        prompt,
                        line,
                        action,
                    }
                }
                LineEvent::Cancel => self.status = lang::t("status.info.cancelled").into(),
                LineEvent::Submit(text) => self.run(action.with_text(text)),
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
                let mut term = o;
                if term.handle_key(k) {
                    self.updating = false;
                    self.run(Comando::Reload);
                } else {
                    self.mode = Mode::Output(term);
                }
            }
        }
    }

    fn normal_key(&mut self, k: KeyEvent) {
        let shifted = k.modifiers.contains(KeyModifiers::SHIFT);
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
            KeyCode::Char(ch) if ch.eq_ignore_ascii_case(&'g') && !shifted => Comando::AskGoto,
            KeyCode::Char(':') => Comando::AskCommand,
            KeyCode::Char('/') => Comando::AskArtexCommand,
            KeyCode::Char('d') => Comando::AskDelete,
            KeyCode::Char('z') => Comando::AskArchive,
            KeyCode::Char('t' | 'T') => Comando::OpenThemes,
            KeyCode::Char(' ') => Comando::Mark(Mark::Select),
            KeyCode::Char('F' | 'f') => Comando::AskFind,
            KeyCode::Char(ch) if ch.eq_ignore_ascii_case(&'c') && !shifted => {
                self.marked.clear();
                Comando::Mark(Mark::Copy)
            }
            KeyCode::Char(ch) if ch.eq_ignore_ascii_case(&'c') => Comando::Mark(Mark::Copy),
            KeyCode::Char(ch) if ch.eq_ignore_ascii_case(&'x') && !shifted => {
                self.marked.clear();
                Comando::Mark(Mark::Cut)
            }
            KeyCode::Char(ch) if ch.eq_ignore_ascii_case(&'x') => Comando::Mark(Mark::Cut),
            KeyCode::Char('D') => Comando::Mark(Mark::Delete),
            KeyCode::Char('v' | 'V') => Comando::Paste,
            KeyCode::Esc => Comando::ClearMarks,

            KeyCode::Char(ch) if ch.eq_ignore_ascii_case(&'g') && shifted => Comando::OpenDisks,
            KeyCode::Char('l' | 'L') => Comando::OpenLanguages,
            KeyCode::Char('u' | 'U') => Comando::OpenUpdate,
            _ => return,
        };
        self.run(comando);
    }

}
