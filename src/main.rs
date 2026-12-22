//! Explorer — explorador de arquivos no terminal.
//!
//! Módulos (cada um cuida de uma coisa e falha sozinho):
//!   app      estado e ações        keys    teclado          ui       desenho
//!   menu     menus de escolha      open    abrir/executar   editor   editor nativo
//!   archive  zip / tar.gz          fsops   copiar/mover...  sizes    tamanho de pastas
//!   term     terminal              safe    isolamento de panics   util  utilidades

mod app;
mod archive;
mod config;
mod editor;
mod fsops;
mod keys;
mod lang;
mod menu;
mod open;
mod safe;
mod shell;
mod sizes;
mod term;
mod ui;
mod update;
mod util;

use app::{App, Mode};
use crossterm::event::{self, Event};
use std::{
    env, fs,
    io::{self, Write},
    path::PathBuf,
    time::{Duration, Instant},
};

/// DPS (desenhos por segundo) usado quando `[General] DPS` não existe ou é inválido.
const DEFAULT_DPS: u32 = 30;
/// Teto de DPS.
const MAX_DPS: u32 = 999;

/// Lê `[General] DPS` a cada frame, então dá pra mudar o valor com o programa rodando
/// (se o seu Config recarrega o arquivo) sem reiniciar o loop.
fn frame_duration(app: &App) -> Duration {
    let dps = app
        .config
        .get_as::<u32>("General", "DPS")
        .unwrap_or(DEFAULT_DPS)
        .clamp(1, MAX_DPS);
    Duration::from_secs_f64(1.0 / dps as f64)
}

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
    let exe = std::env::current_exe()?;
    let mut app = App::new(start);
    let _guard = term::TermGuard::new()?;
    let mut out = io::stdout();

    // controle de ritmo + medidor de DPS
    let mut next_frame = Instant::now();
    let mut drawn: u32 = 0;
    let mut window = Instant::now();

    'main: loop {
        // dorme até o próximo frame, mas acorda na hora se chegar tecla
        let timeout = next_frame.saturating_duration_since(Instant::now());
        let mut forced = false;
        if event::poll(timeout)? {
            loop {
                match event::read()? {
                    Event::Key(k) => {
                        if app.on_key(k) || app.quit {
                            break 'main;
                        }
                        forced = true;
                        if app.pending_install {
                            break; // para de ler teclas e vai instalar
                        }
                    }
                    Event::Resize(..) => forced = true,
                    _ => {}
                }
                if !event::poll(Duration::ZERO)? {
                    break;
                }
                if app.restart {
                    update::restart(&exe)?;
                }
            }
        }

        // estado: tamanhos, jobs e auto-refresh da pasta (barato, roda todo ciclo)
        app.poll();

        if !forced && Instant::now() < next_frame {
            continue;
        }

        // ---- desenho
        match safe::run("desenho", || ui::draw(&mut app, &mut out)) {
            Ok(r) => r?,
            Err(msg) => {
                app.mode = Mode::Normal;
                app.status = msg;
            }
        }
        out.flush()?;

        // ---- medidor: atualiza app.dps uma vez por segundo
        drawn += 1;
        let el = window.elapsed();
        if el >= Duration::from_secs(1) {
            app.dps = (drawn as f64 / el.as_secs_f64()).round() as u32;
            drawn = 0;
            window = Instant::now();
        }

        // ---- agenda o próximo frame (sem acumular atraso)
        let frame = frame_duration(&app);
        let now = Instant::now();
        next_frame = if forced {
            now + frame
        } else {
            next_frame + frame
        };
        if next_frame <= now {
            next_frame = now + frame;
        }
    }
    Ok(())
}

// Notes

// Linguas em Breve
// ----------------
// Chinês Simplificado (zh-CN),
// Japonês (ja-JP)
// Coreano (ko-KR)
// Russo (ru-RU)
// Polonês (pl-PL)
