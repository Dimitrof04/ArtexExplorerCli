//! Aplicação das cores e dos estilos no terminal.

use std::io;
use std::io::Write;

use crossterm::queue;
use crossterm::style::{
    Attribute, Color, Print, SetAttribute, SetBackgroundColor, SetForegroundColor,
};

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

/// Volta ao texto normal sem mexer nas cores nem na inversão da linha selecionada
/// (por isso não usa `Attribute::Reset`).
const NORMAL: &[Attribute] = &[
    Attribute::NormalIntensity,
    Attribute::NoUnderline,
    Attribute::NoItalic,
];

/// Tags aceitas no config.ini.
const TAGS: &[(&str, &[Attribute])] = &[
    ("<n>", NORMAL),
    ("<S>", &[Attribute::Bold]),
    ("<~>", &[Attribute::Underlined]),
    ("<i>", &[Attribute::Italic]),
];

/// Se `text` começa com uma tag, devolve os atributos dela e o resto do texto.
fn parse_tag(text: &str) -> Option<(&'static [Attribute], &str)> {
    TAGS.iter()
        .find_map(|&(tag, attrs)| text.strip_prefix(tag).map(|rest| (attrs, rest)))
}

fn set_attributes(out: &mut impl Write, attrs: &[Attribute]) -> io::Result<()> {
    for &attr in attrs {
        queue!(out, SetAttribute(attr))?;
    }
    Ok(())
}

/// Imprime `text` interpretando as tags, com no máximo `max` caracteres visíveis
/// (as tags não contam). O estilo não passa para o texto seguinte.
pub(super) fn print_tagged(out: &mut impl Write, mut text: &str, max: usize) -> io::Result<()> {
    let mut printed = 0;
    while let Some(c) = text.chars().next() {
        if let Some((attrs, rest)) = parse_tag(text) {
            set_attributes(out, attrs)?;
            text = rest;
            continue;
        }
        if printed == max {
            break;
        }
        queue!(out, Print(c))?;
        printed += 1;
        text = &text[c.len_utf8()..];
    }
    set_attributes(out, NORMAL)
}