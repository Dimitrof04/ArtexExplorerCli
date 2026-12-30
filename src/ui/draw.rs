//! Desenho da tela.

use std::io;
use std::io::Write;

use crossterm::cursor::{Hide, MoveTo};
use crossterm::{queue, terminal};
use crossterm::style::{Attribute, Print, ResetColor, SetAttribute};
use crossterm::terminal::{Clear, ClearType};

use crate::app::{App, Mode};
use crate::lang;

use super::config::UiTheme;
use super::colors::{apply_colors, apply_normal};
use super::prompt::draw_input;
use super::bar::{BarContext, render_bar};
use super::layout::split_alignment;
use super::list::list_rows;
use super::menu::menu_rows;
use super::output::output_rows;

pub fn draw(app: &mut App, out: &mut impl Write) -> io::Result<()> {
    let (tw, th) = terminal::size()?;
    let (w, h) = (tw as usize, th as usize);

    if let Mode::Editor(ed) = &mut app.mode {
        return ed.draw(out, w, h);
    }
    queue!(out, Hide)?;

    let theme = UiTheme::from_config(&app.config);
    let help_rows: usize = if theme.show_keys { 3 } else { 0 };
    let visible = h.saturating_sub(3 + help_rows).max(1);
    let inner = w.saturating_sub(2);

    if app.selected < app.scroll {
        app.scroll = app.selected;
    }
    if app.selected >= app.scroll + visible {
        app.scroll = app.selected + 1 - visible;
    }

    let bar_ctx = BarContext::from_app(app, &theme);

    apply_normal(out, &theme)?;

    // ---- borda superior
    let top_bar = render_bar(
        &app.config,
        "TopBar",
        &bar_ctx,
        inner,
        theme.corner,
        Some("{path}"),
        Some("{min}/{total}"),
    );
    queue!(
        out,
        MoveTo(0, 0),
        Clear(ClearType::CurrentLine),
        Print(top_bar)
    )?;

    // ---- corpo
    let mut rows = match &app.mode {
        Mode::Menu(m) => menu_rows(m, inner, theme.selected_char),
        Mode::Output(o) => output_rows(o, inner, visible),
        _ => list_rows(app, visible, w, &theme),
    };
    rows.truncate(visible);
    let blank = format!("|{}|", " ".repeat(inner));
    let has_custom_selected = theme.selected_bg.is_some() || theme.selected_fg.is_some();

    for row in 0..visible {
        queue!(
            out,
            MoveTo(0, (row + 1) as u16),
            Clear(ClearType::CurrentLine)
        )?;
        match rows.get(row) {
            Some((line, true)) => {
                if has_custom_selected {
                    apply_colors(out, theme.selected_bg, theme.selected_fg)?;
                    queue!(out, Print(line), ResetColor)?;
                    apply_normal(out, &theme)?;
                } else {
                    queue!(
                        out,
                        SetAttribute(Attribute::Reverse),
                        Print(line),
                        SetAttribute(Attribute::Reset)
                    )?;
                }
            }
            Some((line, false)) => queue!(out, Print(line))?,
            None => queue!(out, Print(&blank))?,
        }
    }

    // ---- borda inferior
    let yb = (visible + 1) as u16;
    let bottom_bar = render_bar(
        &app.config,
        "BottomBar",
        &bar_ctx,
        inner,
        theme.corner,
        None,
        None,
    );
    queue!(
        out,
        MoveTo(0, yb),
        Clear(ClearType::CurrentLine),
        Print(bottom_bar)
    )?;

    // ---- ajuda (controlada por General.ShowKeys)
    if theme.show_keys {
        let help = lang::lines("help");

        for (i, l) in help.iter().enumerate() {
            queue!(
                out,
                MoveTo(0, yb + 1 + i as u16),
                Clear(ClearType::CurrentLine),
                Print(l.chars().take(w).collect::<String>())
            )?;
        }
    }

    // ---- status / prompt
    let status = match &app.mode {
        Mode::Input { .. } => String::new(), // desenhado logo abaixo
        Mode::Confirm { text, .. } => lang::tf("ui.confirm", &[&text]),
        _ => match split_alignment(&theme.file_format) {
            Err(error) => error.to_string(),
            Ok(_) => format!(
            "{}: {}  {}",
            lang::t("ui.selected"),
            app.marked.len(),
            app.status
            ),
        },
    };
    queue!(
        out,
        MoveTo(0, yb + 1 + help_rows as u16),
        Clear(ClearType::CurrentLine),
        Print(status.chars().take(w).collect::<String>())
    )?;
    if let Mode::Input { prompt, line, .. } = &app.mode {
        draw_input(out, &theme, prompt, line, w, yb + 1 + help_rows as u16)?;
    }
    queue!(out, SetAttribute(Attribute::Reset), ResetColor)?;
    Ok(())
}
