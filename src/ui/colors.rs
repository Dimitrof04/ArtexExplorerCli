//! Aplicação das cores no terminal.

use std::io;
use std::io::Write;

use crossterm::queue;
use crossterm::style::{Color, SetBackgroundColor, SetForegroundColor};

use super::config::UiTheme;

pub(super) fn apply_colors(out: &mut impl Write, bg: Option<Color>, fg: Option<Color>) -> io::Result<()> {
    if let Some(c) = bg {
        queue!(out, SetBackgroundColor(c))?;
    }
    if let Some(c) = fg {
        queue!(out, SetForegroundColor(c))?;
    }
    Ok(())
}

/// Cores "normais" da tela. No modo transparente o fundo volta para o padrão do
/// terminal (SGR 49), assim kitty (`background_opacity`), foot (`alpha`), alacritty,
/// wezterm, ghostty, konsole etc. aplicam a própria transparência. Isso vale também
/// para `Clear`, que apaga usando o fundo atual da célula.
pub(super) fn apply_normal(out: &mut impl Write, theme: &UiTheme) -> io::Result<()> {
    if theme.transparent {
        queue!(out, SetBackgroundColor(Color::Reset))?;
        if let Some(c) = theme.normal_fg {
            queue!(out, SetForegroundColor(c))?;
        }
        Ok(())
    } else {
        apply_colors(out, theme.normal_bg, theme.normal_fg)
    }
}
