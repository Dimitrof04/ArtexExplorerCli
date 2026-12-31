//! Desenha o terminal embutido dentro da janelinha.

use std::io::{self, Write};

use crossterm::cursor::{MoveTo, Show};
use crossterm::queue;
use crossterm::style::{
    Attribute, Color, Print, SetAttribute, SetBackgroundColor, SetForegroundColor,
};
use crossterm::terminal::{Clear, ClearType};

use crate::lang;
use crate::term::Term;
use crate::util::fit;

use super::colors::apply_normal;
use super::config::UiTheme;

type Style = (Option<Color>, Option<Color>, bool, bool, bool, bool);

fn color(c: vt100::Color) -> Option<Color> {
    match c {
        vt100::Color::Default => None,
        vt100::Color::Idx(i) => Some(Color::AnsiValue(i)),
        vt100::Color::Rgb(r, g, b) => Some(Color::Rgb { r, g, b }),
    }
}

/// `colored`: true = cores do comando; false = tudo na cor do tema.
fn set_style(out: &mut impl Write, theme: &UiTheme, s: Style) -> io::Result<()> {
    let (fg, bg, bold, italic, underline, inverse) = s;
    queue!(out, SetAttribute(Attribute::Reset))?;
    apply_normal(out, theme)?;
    if let Some(c) = fg {
        queue!(out, SetForegroundColor(c))?;
    }
    if let Some(c) = bg {
        queue!(out, SetBackgroundColor(c))?;
    }
    for (on, attr) in [
        (bold, Attribute::Bold),
        (italic, Attribute::Italic),
        (underline, Attribute::Underlined),
        (inverse, Attribute::Reverse),
    ] {
        if on {
            queue!(out, SetAttribute(attr))?;
        }
    }
    Ok(())
}

pub(super) fn draw_output(
    out: &mut impl Write,
    term: &Term,
    theme: &UiTheme,
    inner: usize,
    visible: usize,
    colored: bool,
) -> io::Result<()> {
    let rows = visible.saturating_sub(1) as u16;
    let cols = inner.saturating_sub(1) as u16;
    term.resize(rows, cols);

    // ---- cabeçalho
    let state = match term.exit_code() {
        None => lang::t("ui.output.running").to_string(),
        Some(code) => format!("exit {}", code),
    };
    let head = format!(" $ {}  [{}]", term.title, state);
    queue!(
        out,
        MoveTo(0, 1),
        Clear(ClearType::CurrentLine),
        Print(format!("|{}|", fit(&head, inner)))
    )?;

    // ---- tela do comando
    let parser = term.parser.lock().unwrap();
    let screen = parser.screen();
    let plain: Style = (None, None, false, false, false, false);

    for r in 0..rows {
        let y = r + 2;
        queue!(out, MoveTo(0, y), Clear(ClearType::CurrentLine), Print("| "))?;
        let mut current = plain;
        for c in 0..cols {
            let Some(cell) = screen.cell(r, c) else {
                queue!(out, Print(' '))?;
                continue;
            };
            if cell.is_wide_continuation() {
                continue;
            }
            let style = if colored {
                (
                    color(cell.fgcolor()),
                    color(cell.bgcolor()),
                    cell.bold(),
                    cell.italic(),
                    cell.underline(),
                    cell.inverse(),
                )
            } else {
                plain
            };
            if style != current {
                set_style(out, theme, style)?;
                current = style;
            }
            let text = if cell.has_contents() { cell.contents() } else { " " };
            queue!(out, Print(text))?;
        }
        if current != plain {
            set_style(out, theme, plain)?;
        }
        queue!(out, MoveTo((inner + 1) as u16, y), Print('|'))?;
    }
    Ok(())
}

/// Mostra o cursor (ex.: senha do sudo). Chamar no fim do draw.
pub(super) fn show_cursor(out: &mut impl Write, term: &Term) -> io::Result<()> {
    let parser = term.parser.lock().unwrap();
    let screen = parser.screen();
    if term.exit_code().is_none() && !screen.hide_cursor() && screen.scrollback() == 0 {
        let (r, c) = screen.cursor_position();
        queue!(out, MoveTo(c + 2, r + 2), Show)?;
    }
    Ok(())
}