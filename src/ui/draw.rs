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
use super::colors::{apply_colors, apply_normal, print_tagged_on};
use super::prompt::draw_input;
use super::bar::{BarContext, render_bar};
use super::layout::split_alignment;
use super::list::list_rows;
use super::menu::menu_rows;
use super::output::{draw_output, show_cursor};

pub fn draw(app: &mut App, out: &mut impl Write) -> io::Result<()> {
    let (tw, th) = terminal::size()?;
    let (w, h) = (tw as usize, th as usize);

    // recarrega o Config.lua se o usuário salvou alguma mudança
    app.config.reload_if_changed();
    if let Some(e) = app.config.take_error() {
        app.status = lang::tf("status.error.config_fallback", &[&e]);
    }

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

    // linhas divididas entre as faixas: a caixa, ou a janela toda com <Cs>
    let total = if theme.full_window { h } else { visible + 2 };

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
    let line_theme = start_line(out, &theme, 0, total)?;
    print_tagged_on(out, &top_bar, w, line_theme.normal_fg)?;

    // ---- corpo
    let mut rows = match &app.mode {
        Mode::Menu(m) => menu_rows(m, inner, theme.selected_char),
        Mode::Output(_) => Vec::new(), // o terminal é desenhado à parte
        _ => list_rows(app, visible, w, &theme),
    };
    rows.truncate(visible);
    let blank = format!("|{}|", " ".repeat(inner));
    let has_custom_selected = theme.selected_bg.is_some() || theme.selected_fg.is_some();

    // na saída de comando o laço abaixo é pulado
    let body = if let Mode::Output(term) = &app.mode {
        // ArtexColorOutput = 0 -> cores do próprio comando
        let colored = theme.artex_color_output == 0;
        // sem faixas dentro do terminal embutido
        let plain = theme.for_row(total, total);
        queue!(out, ResetColor)?;
        apply_normal(out, &plain)?;
        draw_output(out, term, &plain, inner, visible, colored)?;
        0
    } else {
        visible
    };

    for row in 0..body {
        let line_theme = start_line(out, &theme, row + 1, total)?;
        let fg = line_theme.normal_fg;
        match rows.get(row) {
            Some((line, true)) => {
                if has_custom_selected {
                    apply_colors(out, theme.selected_bg, theme.selected_fg)?;
                    print_tagged_on(out, line, w, theme.selected_fg.or(fg))?;
                    queue!(out, ResetColor)?;
                    apply_normal(out, &line_theme)?;
                } else {
                    queue!(out, SetAttribute(Attribute::Reverse))?;
                    print_tagged_on(out, line, w, fg)?;
                    queue!(out, SetAttribute(Attribute::Reset))?;
                }
            }
            Some((line, false)) => print_tagged_on(out, line, w, fg)?,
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
    let line_theme = start_line(out, &theme, visible + 1, total)?;
    print_tagged_on(out, &bottom_bar, w, line_theme.normal_fg)?;

    // ---- ajuda (controlada por General.ShowKeys)
    if theme.show_keys {
        let help = lang::lines("help");

        for (i, l) in help.iter().enumerate() {
            start_line(out, &theme, visible + 2 + i, total)?;
            queue!(
                out,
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
    let status_theme = start_line(out, &theme, visible + 2 + help_rows, total)?;
    queue!(
        out,
        Print(status.chars().take(w).collect::<String>())
    )?;
    if let Mode::Input { prompt, line, .. } = &app.mode {
        draw_input(out, &status_theme, prompt, line, w, yb + 1 + help_rows as u16)?;
    }
    queue!(out, SetAttribute(Attribute::Reset), ResetColor)?;
    if let Mode::Output(term) = &app.mode {
        show_cursor(out, term)?;
    }
    Ok(())
}

/// Posiciona na linha `row`, aplica as cores da faixa dela e limpa a linha.
fn start_line(
    out: &mut impl Write,
    theme: &UiTheme,
    row: usize,
    total: usize,
) -> io::Result<UiTheme> {
    let line_theme = theme.for_row(row, total);
    queue!(out, MoveTo(0, row as u16), ResetColor)?;
    apply_normal(out, &line_theme)?;
    queue!(out, Clear(ClearType::CurrentLine))?;
    Ok(line_theme)
}