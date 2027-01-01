//! Aplicação das cores e dos estilos no terminal.

use std::io;
use std::io::Write;

use crossterm::queue;
use crossterm::style::{
    Attribute, Color, Print, SetAttribute, SetBackgroundColor, SetForegroundColor,
};

use crate::util::parse_hex_color;

use super::config::UiTheme;

/// Máximo de faixas do divisor (C1 a C12).
const MAX_BANDS: usize = 12;

enum ColorTag {
    /// `<C#rrggbb>`: cor do texto a partir daqui.
    Text(Color),
    /// `<C1#rrggbb>` a `<C12#rrggbb>`: uma faixa do divisor.
    Band(usize, Color),
    /// `<Cs>`: o divisor vai até a última linha da janela.
    Full,
    /// `<C!>`: volta à cor normal.
    End,
}

/// Se `text` começa com uma tag de cor válida, devolve a tag e o resto.
fn parse_color_tag(text: &str) -> Option<(ColorTag, &str)> {
    let body = text.strip_prefix("<C")?;
    let (inner, rest) = body.split_once('>')?;
    let tag = match inner {
        "!" => ColorTag::End,
        "s" => ColorTag::Full,
        _ => {
            let (id, hex) = inner.split_at(inner.find('#')?);
            if hex.len() != 7 || !hex[1..].bytes().all(|b| b.is_ascii_hexdigit()) {
                return None;
            }
            let (r, g, b) = parse_hex_color(hex)?;
            let color = Color::Rgb { r, g, b };
            if id.is_empty() {
                ColorTag::Text(color)
            } else {
                let n = id.parse::<usize>().ok().filter(|n| (1..=MAX_BANDS).contains(n))?;
                ColorTag::Band(n, color)
            }
        }
    };
    Some((tag, rest))
}

/// Valor de cor do Config.ini: uma cor só ou várias faixas.
pub(super) struct ColorSpec {
    /// Em ordem de id. Vazio = sem cor definida.
    pub(super) colors: Vec<Color>,
    pub(super) full_window: bool,
}

/// Aceita `#rrggbb` (formato antigo), `<C#rrggbb>` ou `<C1#..><C2#..>...<Cs>`.
pub(super) fn parse_spec(raw: Option<&str>) -> ColorSpec {
    let mut bands: [Option<Color>; MAX_BANDS] = [None; MAX_BANDS];
    let mut single = None;
    let mut full_window = false;
    let mut text = raw.unwrap_or("").trim();

    while !text.is_empty() {
        if let Some((tag, rest)) = parse_color_tag(text) {
            match tag {
                ColorTag::Text(c) => single = Some(c),
                ColorTag::Band(n, c) => bands[n - 1] = Some(c),
                ColorTag::Full => full_window = true,
                ColorTag::End => {}
            }
            text = rest;
        } else {
            let mut chars = text.chars();
            chars.next();
            text = chars.as_str();
        }
    }

    let mut colors: Vec<Color> = bands.iter().flatten().copied().collect();
    if colors.is_empty() {
        let plain = raw
            .and_then(parse_hex_color)
            .map(|(r, g, b)| Color::Rgb { r, g, b });
        colors.extend(single.or(plain));
    }
    ColorSpec { colors, full_window }
}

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

/// Quantos caracteres de `text` aparecem na tela (tags não contam).
#[allow(dead_code)]
pub(super) fn visible_len(mut text: &str) -> usize {
    let mut len = 0;
    while let Some(c) = text.chars().next() {
        if let Some((_, rest)) = parse_tag(text) {
            text = rest;
        } else if let Some((_, rest)) = parse_color_tag(text) {
            text = rest;
        } else {
            len += 1;
            text = &text[c.len_utf8()..];
        }
    }
    len
}

/// Igual a `print_tagged_on`, para quem não informa a cor normal da linha.
pub(super) fn print_tagged(out: &mut impl Write, text: &str, max: usize) -> io::Result<()> {
    print_tagged_on(out, text, max, None)
}

/// Imprime `text` interpretando as tags, com no máximo `max` caracteres visíveis
/// (as tags não contam). O estilo e a cor não passam para o texto seguinte.
/// `base_fg` é a cor para onde `<C!>` volta.
pub(super) fn print_tagged_on(
    out: &mut impl Write,
    mut text: &str,
    max: usize,
    base_fg: Option<Color>,
) -> io::Result<()> {
    let base = base_fg.unwrap_or(Color::Reset);
    let mut printed = 0;
    let mut colored = false;
    while let Some(c) = text.chars().next() {
        if let Some((attrs, rest)) = parse_tag(text) {
            set_attributes(out, attrs)?;
            text = rest;
            continue;
        }
        if let Some((tag, rest)) = parse_color_tag(text) {
            match tag {
                ColorTag::Text(color) => {
                    queue!(out, SetForegroundColor(color))?;
                    colored = true;
                }
                ColorTag::End => {
                    queue!(out, SetForegroundColor(base))?;
                    colored = false;
                }
                // Só fazem sentido em [Normal]; no meio do texto são ignoradas.
                ColorTag::Band(..) | ColorTag::Full => {}
            }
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
    if colored {
        queue!(out, SetForegroundColor(base))?;
    }
    set_attributes(out, NORMAL)
}