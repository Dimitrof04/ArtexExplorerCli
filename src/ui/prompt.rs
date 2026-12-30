//! Desenho da linha de digitação e do menu de sugestões.

use std::io::{self, Write};

use crossterm::cursor::MoveTo;
use crossterm::queue;
use crossterm::style::{Attribute, Color, Print, SetAttribute, SetForegroundColor, ResetColor};

use crate::input::LineInput;
use crate::util::fit;

use super::colors::apply_normal;
use super::config::UiTheme;

const MENU_ROWS: usize = 8;

/// `y` é a linha do status; o cursor já deve estar nela, limpa.
pub(super) fn draw_input(
    out: &mut impl Write,
    theme: &UiTheme,
    prompt: &str,
    line: &LineInput,
    width: usize,
    y: u16,
) -> io::Result<()> {
    let prompt: String = prompt.chars().take(width.saturating_sub(10)).collect();
    let room = width.saturating_sub(prompt.chars().count()).max(1);
    let text: Vec<char> = line.text().chars().collect();
    // texto maior que a tela: rola para o cursor continuar visível
    let first = (line.cursor + 1).saturating_sub(room);
    let ghost: Vec<char> = line.ghost_tail().chars().collect();

    queue!(out, MoveTo(0, y), Print(&prompt))?;
    for col in 0..room {
        let i = first + col;
        let (c, is_ghost) = match text.get(i) {
            Some(c) => (*c, false),
            None => match ghost.get(i - text.len()) {
                Some(c) => (*c, true),
                None if i == line.cursor => (' ', false),
                None => break,
            },
        };
        if is_ghost {
            queue!(out, SetForegroundColor(Color::DarkGrey))?;
        }
        if i == line.cursor {
            queue!(out, SetAttribute(Attribute::Reverse))?;
        }
        queue!(out, Print(c), SetAttribute(Attribute::Reset), ResetColor)?;
        apply_normal(out, theme)?;
    }

    // menu do TAB, por cima das linhas acima do status
    let Some(menu) = &line.popup else {
        return Ok(());
    };
    let rows = menu.items.len().min(MENU_ROWS).min(y as usize);
    if rows == 0 {
        return Ok(());
    }
    let top = (menu.sel + 1).saturating_sub(rows);
    let longest = menu.items.iter().map(|s| s.label.chars().count()).max();
    let w = (longest.unwrap_or(0) + 2).min(width);
    let x = prompt.chars().count().min(width.saturating_sub(w));
    for row in 0..rows {
        let i = top + row;
        queue!(out, MoveTo(x as u16, y - (rows - row) as u16))?;
        if i == menu.sel {
            queue!(out, SetAttribute(Attribute::Reverse))?;
        }
        let item = format!(" {}", menu.items[i].label);
        queue!(out, Print(fit(&item, w)), SetAttribute(Attribute::Reset))?;
        apply_normal(out, theme)?;
    }
    Ok(())
}
