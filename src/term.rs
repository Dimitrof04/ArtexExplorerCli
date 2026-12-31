//! Terminal: entrar/sair do modo "tela cheia", rodar programas externos
//! e o terminal embutido (PTY + vt100) da janelinha.

use std::cell::Cell;
use std::io::{self, Read, Write};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;

use crossterm::{
    cursor::{Hide, Show},
    event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers},
    execute,
    terminal::{self, Clear, ClearType, EnterAlternateScreen, LeaveAlternateScreen},
};
use portable_pty::{native_pty_system, Child, CommandBuilder, MasterPty, PtySize};

pub struct TermGuard;

impl TermGuard {
    pub fn new() -> io::Result<Self> {
        terminal::enable_raw_mode()?;
        execute!(io::stdout(), EnterAlternateScreen, Hide)?;
        Ok(TermGuard)
    }
}

impl Drop for TermGuard {
    fn drop(&mut self) {
        let _ = execute!(io::stdout(), Show, LeaveAlternateScreen);
        let _ = terminal::disable_raw_mode();
    }
}

struct Resume;
impl Drop for Resume {
    fn drop(&mut self) {
        let _ = terminal::enable_raw_mode();
        let _ = execute!(io::stdout(), EnterAlternateScreen, Hide, Clear(ClearType::All));
    }
}

/// Sai da tela do explorador, roda `f` (nano, python, .exe...) e volta.
/// Volta mesmo se `f` der panic.
pub fn suspend<T>(f: impl FnOnce() -> T) -> io::Result<T> {
    execute!(io::stdout(), Show, LeaveAlternateScreen)?;
    terminal::disable_raw_mode()?;
    let _resume = Resume;
    Ok(f())
}

pub fn pause() {
    let _ = io::stdout().flush();
    let mut s = String::new();
    let _ = io::stdin().read_line(&mut s);
}

// ---------------- terminal embutido ----------------

type Writer = Arc<Mutex<Box<dyn Write + Send>>>;

pub struct Term {
    pub title: String,
    pub parser: Arc<Mutex<vt100::Parser>>,
    master: Box<dyn MasterPty + Send>,
    writer: Writer,
    child: Mutex<Box<dyn Child + Send + Sync>>,
    size: Cell<(u16, u16)>,
    scroll: usize,
    dirty: Arc<AtomicBool>, // chegou saída nova
    ended: bool,            // o fim do comando já foi avisado
}

fn err(e: impl std::fmt::Display) -> io::Error {
    io::Error::other(e.to_string())
}

fn pty_size(rows: u16, cols: u16) -> PtySize {
    PtySize { rows, cols, pixel_width: 0, pixel_height: 0 }
}

/// (linhas, colunas) úteis dentro da janelinha. Mesma conta do draw.rs.
pub fn box_size(show_keys: bool) -> io::Result<(u16, u16)> {
    let (w, h) = terminal::size()?;
    let help = if show_keys { 3 } else { 0 };
    // -3 das bordas/status, -1 do cabeçalho
    let rows = h.saturating_sub(3 + help + 1).max(1);
    // -2 das bordas laterais, -1 do espaço à esquerda
    let cols = w.saturating_sub(3).max(1);
    Ok((rows, cols))
}

impl Term {
    pub fn spawn(command: &str, cwd: &Path, (rows, cols): (u16, u16)) -> io::Result<Term> {
        let pair = native_pty_system().openpty(pty_size(rows, cols)).map_err(err)?;

        let mut cmd = CommandBuilder::new("sh");
        cmd.args(["-c", command]);
        cmd.cwd(cwd);
        cmd.env("TERM", "xterm-256color");
        cmd.env("COLORTERM", "truecolor");

        let child = pair.slave.spawn_command(cmd).map_err(err)?;
        drop(pair.slave); // sem isso o leitor nunca recebe EOF

        let mut reader = pair.master.try_clone_reader().map_err(err)?;
        let writer: Writer = Arc::new(Mutex::new(pair.master.take_writer().map_err(err)?));
        let parser = Arc::new(Mutex::new(vt100::Parser::new(rows, cols, 2000)));

        let (p, wr) = (parser.clone(), writer.clone());
        let dirty = Arc::new(AtomicBool::new(false));
        let d = dirty.clone();
        thread::spawn(move || {
            let mut buf = [0u8; 4096];
            while let Ok(n) = reader.read(&mut buf) {
                if n == 0 {
                    break;
                }
                let data = &buf[..n];
                let mut parser = p.lock().unwrap();
                parser.process(data);

                // Alguns programas (fetch, etc.) perguntam coisas ao terminal e esperam resposta.
                let has = |s: &[u8]| data.windows(s.len()).any(|x| x == s);
                let mut reply = String::new();
                if has(b"\x1b[6n") {
                    let (r, c) = parser.screen().cursor_position();
                    reply.push_str(&format!("\x1b[{};{}R", r + 1, c + 1));
                }
                if has(b"\x1b[c") {
                    reply.push_str("\x1b[?1;2c");
                }
                drop(parser);
                d.store(true, Ordering::Release);
                if !reply.is_empty() {
                    let mut w = wr.lock().unwrap();
                    let _ = w.write_all(reply.as_bytes());
                    let _ = w.flush();
                }
            }
        });

        Ok(Term {
            title: command.to_string(),
            parser,
            master: pair.master,
            writer,
            child: Mutex::new(child),
            size: Cell::new((rows, cols)),
            scroll: 0,
            dirty,
            ended: false,
        })
    }

    /// None enquanto roda; Some(código) quando termina.
    pub fn exit_code(&self) -> Option<u32> {
        let mut child = self.child.lock().unwrap();
        child.try_wait().ok().flatten().map(|s| s.exit_code())
    }

    /// true se a tela precisa ser redesenhada.
    pub fn poll(&mut self) -> bool {
        let new = self.dirty.swap(false, Ordering::AcqRel);
        let just_ended = !self.ended && self.exit_code().is_some();
        self.ended |= just_ended;
        new || just_ended
    }

    /// None enquanto roda; Some(true) se terminou com sucesso.
    pub fn finished(&self) -> Option<bool> {
        self.exit_code().map(|code| code == 0)
    }

    pub fn resize(&self, rows: u16, cols: u16) {
        if rows == 0 || cols == 0 || self.size.get() == (rows, cols) {
            return;
        }
        self.size.set((rows, cols));
        let _ = self.master.resize(pty_size(rows, cols));
        self.parser.lock().unwrap().screen_mut().set_size(rows, cols);
    }

    fn scroll_by(&mut self, delta: isize) {
        let mut parser = self.parser.lock().unwrap();
        parser.screen_mut().set_scrollback(self.scroll.saturating_add_signed(delta));
        self.scroll = parser.screen().scrollback();
    }

    /// Trata uma tecla. Devolve true quando a janela deve ser fechada.
    pub fn handle_key(&mut self, key: KeyEvent) -> bool {
        if key.kind == KeyEventKind::Release {
            return false;
        }
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        let shift = key.modifiers.contains(KeyModifiers::SHIFT);
        let page = self.size.get().0 as isize;

        match key.code {
            KeyCode::PageUp if shift => self.scroll_by(page),
            KeyCode::PageDown if shift => self.scroll_by(-page),
            _ if self.exit_code().is_some() => {
                // terminou: as setas rolam o histórico
                match key.code {
                    KeyCode::Esc | KeyCode::Enter | KeyCode::Char('q') => return true,
                    KeyCode::Up => self.scroll_by(1),
                    KeyCode::Down => self.scroll_by(-1),
                    KeyCode::PageUp => self.scroll_by(page),
                    KeyCode::PageDown => self.scroll_by(-page),
                    KeyCode::Home => self.scroll_by(isize::MAX),
                    KeyCode::End => self.scroll_by(isize::MIN),
                    _ => {}
                }
            }
            KeyCode::Char('q') if ctrl => {
                let _ = self.child.lock().unwrap().kill();
            }
            _ => self.send(key),
        }
        false
    }

    fn send(&mut self, key: KeyEvent) {
        let app_cursor = self.parser.lock().unwrap().screen().application_cursor();
        let arrow = |c: char| format!("\x1b{}{}", if app_cursor { 'O' } else { '[' }, c).into_bytes();

        let mut bytes = match key.code {
            KeyCode::Char(c) if key.modifiers.contains(KeyModifiers::CONTROL) && c.is_ascii_alphabetic() => {
                vec![(c.to_ascii_lowercase() as u8) & 0x1f]
            }
            KeyCode::Char(c) => c.to_string().into_bytes(),
            KeyCode::Enter => b"\r".to_vec(),
            KeyCode::Backspace => vec![0x7f],
            KeyCode::Tab => b"\t".to_vec(),
            KeyCode::BackTab => b"\x1b[Z".to_vec(),
            KeyCode::Esc => vec![0x1b],
            KeyCode::Up => arrow('A'),
            KeyCode::Down => arrow('B'),
            KeyCode::Right => arrow('C'),
            KeyCode::Left => arrow('D'),
            KeyCode::Home => arrow('H'),
            KeyCode::End => arrow('F'),
            KeyCode::Insert => b"\x1b[2~".to_vec(),
            KeyCode::Delete => b"\x1b[3~".to_vec(),
            KeyCode::PageUp => b"\x1b[5~".to_vec(),
            KeyCode::PageDown => b"\x1b[6~".to_vec(),
            _ => return,
        };
        if key.modifiers.contains(KeyModifiers::ALT) {
            bytes.insert(0, 0x1b);
        }
        self.scroll_by(isize::MIN); // digitou: volta para o fim
        let mut w = self.writer.lock().unwrap();
        let _ = w.write_all(&bytes);
        let _ = w.flush();
    }
}

impl Drop for Term {
    fn drop(&mut self) {
        let _ = self.child.lock().unwrap().kill();
    }
}