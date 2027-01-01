//! Leitura das keys do Config.ini (tema da tela).

use crossterm::style::Color;

use crate::config::Config;
use crate::util::parse_hex_color;

use super::colors::parse_spec;

/// Formato usado quando `[File] format` não existe no Config.ini (igual ao layout antigo).
const DEFAULT_FILE_FORMAT: &str = "{Fname} <R> {type} {size} {date} {$Intens + Intens} {bar}{%%}";

#[derive(Clone)]
pub(super) struct UiTheme {
    pub(super) corner: char,
    pub(super) selected_char: char,
    /// `[General] multpliselectedd`: char dos itens selecionados.
    pub(super) multi_char: char,
    pub(super) show_keys: bool,
    pub(super) max_float: usize,
    pub(super) mode: String,
    pub(super) file_format: String,
    pub(super) bar_fill: char,
    pub(super) bar_empty: char,
    pub(super) bar_width: usize,
    pub(super) normal_bg: Option<Color>,
    pub(super) normal_fg: Option<Color>,
    pub(super) selected_bg: Option<Color>,
    pub(super) selected_fg: Option<Color>,
    pub(super) artex_color_output: u8,
    /// Faixas de `[Normal] Background` e `TextColor`.
    bg_bands: Vec<Color>,
    fg_bands: Vec<Color>,
    /// `<Cs>`: as faixas vão até a última linha da janela.
    pub(super) full_window: bool,
    /// `[General] TerminalTransparancy = 1`: não pinta o fundo; usa o do terminal.
    pub(super) transparent: bool,
}

/// Lê `[General] TerminalTransparancy` (1 = sim, 0 = não; padrão 0).
/// Também aceita a grafia `TerminalTransparency`. Fica `pub` para o editor nativo
/// e outros módulos poderem seguir a mesma regra.
pub fn terminal_transparent(cfg: &Config) -> bool {
    cfg.get_as::<u8>("General", "TerminalTransparancy")
        .or_else(|| cfg.get_as::<u8>("General", "TerminalTransparency"))
        .unwrap_or(0)
        != 0
}

impl UiTheme {
    pub(super) fn from_config(cfg: &Config) -> Self {
        let transparent = terminal_transparent(cfg);
        let bg = parse_spec(cfg.getconfig("Normal", "Background"));
        let fg = parse_spec(cfg.getconfig("Normal", "TextColor"));
        let full_window = bg.full_window || fg.full_window;
        // Transparente: ignora [Normal] Background (qualquer fundo explícito
        // fica opaco e esconde o desktop atrás do terminal).
        let bg_bands = if transparent { Vec::new() } else { bg.colors };
        let fg_bands = fg.colors;
        Self {
            corner: cfg
                .getconfig("General", "Corner")
                .and_then(|s| s.chars().next())
                .unwrap_or('+'),
            selected_char: cfg
                .getconfig("General", "selected")
                .and_then(|s| s.chars().next())
                .unwrap_or('*'),
            multi_char: cfg
                .getconfig("General", "multpliselected")
                .and_then(|s| s.chars().next())
                .unwrap_or('+'),
            show_keys: cfg.get_as::<u8>("General", "ShowKeys").unwrap_or(1) != 0,
            artex_color_output: cfg.get_as::<u8>("General", "ArtexColorOutput").unwrap_or(0),
            max_float: cfg.get_as::<usize>("General", "Maxfloat").unwrap_or(2),
            mode: cfg.get_or("General", "Mode", "sys").to_string(),
            file_format: cfg
                .getconfig("File", "format")
                .filter(|s| !s.trim().is_empty())
                .unwrap_or(DEFAULT_FILE_FORMAT)
                .to_string(),
            bar_fill: cfg
                .getconfig("General", "BarFill")
                .and_then(|s| s.chars().next())
                .unwrap_or('#'),
            bar_empty: cfg
                .getconfig("General", "BarEmpty")
                .and_then(|s| s.chars().next())
                .unwrap_or('-'),
            bar_width: cfg
                .get_as::<usize>("General", "BarWidth")
                .filter(|w| (1..=100).contains(w))
                .unwrap_or(10),
            normal_bg: bg_bands.first().copied(),
            normal_fg: fg_bands.first().copied(),
            bg_bands,
            fg_bands,
            full_window,
            selected_bg: parse_color(cfg.getconfig("Selected", "Background")),
            selected_fg: parse_color(cfg.getconfig("Selected", "TextColor")),
            transparent,
        }
    }

    /// Tema da linha `row`, com as faixas divididas em `total` linhas.
    pub(super) fn for_row(&self, row: usize, total: usize) -> Self {
        let mut theme = self.clone();
        theme.normal_bg = band(&self.bg_bands, row, total);
        theme.normal_fg = band(&self.fg_bands, row, total);
        theme
    }
}

/// Cor única vale para a tela toda; com várias, fora de `total` não há cor.
fn band(colors: &[Color], row: usize, total: usize) -> Option<Color> {
    match colors.len() {
        0 => None,
        1 => Some(colors[0]),
        n if row < total => Some(colors[row * n / total]),
        _ => None,
    }
}

fn parse_color(raw: Option<&str>) -> Option<Color> {
    let (r, g, b) = parse_hex_color(raw?)?;
    Some(Color::Rgb { r, g, b })
}