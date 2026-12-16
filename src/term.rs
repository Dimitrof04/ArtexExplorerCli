//! Terminal: entrar/sair do modo "tela cheia" e rodar programas externos.

use std::io::{self, Write};

use crossterm::{
    cursor::{Hide, Show},
    execute,
    terminal::{self, Clear, ClearType, EnterAlternateScreen, LeaveAlternateScreen},
};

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
