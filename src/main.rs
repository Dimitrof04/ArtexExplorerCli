//! Explorer — explorador de arquivos no terminal.
//! //!
//! //! Módulos (cada um cuida de uma coisa e falha sozinho):
//! //!   app      estado e ações        keys    teclado          ui       desenho
//! //!   menu     menus de escolha      open    abrir/executar   editor   editor nativo
//! //!   archive  zip / tar.gz          fsops   copiar/mover...  sizes    tamanho de pastas
//! //!   term     terminal              safe    isolamento de panics   util  utilidades

mod app;
mod archive;
mod editor;
mod fsops;
mod keys;
mod menu;
mod open;
mod safe;
mod sizes;
mod term;
mod ui;
mod lang;
mod config;

mod util;
use std::{
    env, fs,
    io::{self, Write},
    path::PathBuf,
    time::Duration,
};
use crossterm::event::{self, Event};
use app::{App, Mode};
fn main() -> io::Result<()> {
    safe::install_hook();
    let start: io::Result<PathBuf> = match env::args().nth(1) {
        Some(a) => fs::canonicalize(a).map(util::clean_path),
        None => env::current_dir(),
    };
    let start = match start {
        Ok(p) if p.is_dir() => p,
        _ => {
            eprintln!("Uso: explorer [pasta]");
            std::process::exit(1);
        }
    };
    let mut app = App::new(start);
    let _guard = term::TermGuard::new()?;
    let mut out = io::stdout();
    let mut dirty = true;
    loop {
        if app.poll() {
            dirty = true;
        }
        if dirty {
            match safe::run("desenho", || ui::draw(&mut app, &mut out)) {
                Ok(r) => r?,
                Err(msg) => {
                    app.mode = Mode::Normal;
                    app.status = msg;
                }
            }
            out.flush()?;
            dirty = false;
        }
        if event::poll(Duration::from_millis(80))? {
            match event::read()? {
                Event::Key(k) => {
                    if app.on_key(k) {
                        break;
                    }
                    dirty = true;
                }
                Event::Resize(..) => dirty = true,
                _ => {}
            }
        }
    }
    Ok(())
}