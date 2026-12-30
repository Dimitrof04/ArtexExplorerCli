//! Linhas da lista de arquivos.

use crate::app::{App, Entry, Mark};
use crate::lang;
use crate::util::fmt_size_with_precision;

use super::config::UiTheme;
use super::system::expand_system;
use super::tags::{RowValues, DATE_TAGS, PERCENT_TAGS};
use super::layout::render_row;
use super::datetime::{local_offset_secs, entry_date_time};

fn display_name(e: &Entry) -> String {
    if e.is_parent || !e.name.contains(char::is_whitespace) {
        e.name.clone()
    } else {
        format!("\"{}\"", e.name)
    }
}

/// "50%" (ou "<1%" para tamanhos muito pequenos, porém não vazios).
fn fmt_percent(p: f64) -> String {
    if p > 0.0 && p < 1.0 {
        "<1%".into()
    } else {
        format!("{:.0}%", p)
    }
}

/// Barra com `width` células proporcional a `pct` (0..=100). Sem valor, só espaços
/// (mantém o alinhamento das colunas).
fn make_bar(pct: Option<f64>, width: usize, fill: char, empty: char) -> String {
    let Some(p) = pct else {
        return " ".repeat(width);
    };
    let filled = ((p / 100.0) * width as f64)
        .round()
        .clamp(0.0, width as f64) as usize;
    std::iter::repeat(fill)
        .take(filled)
        .chain(std::iter::repeat(empty).take(width - filled))
        .collect()
}

pub(super) fn list_rows(app: &App, visible: usize, w: usize, theme: &UiTheme) -> Vec<(String, bool)> {
    // "| " + cursor + marca + " " ... " |"  => 7 colunas fora do miolo
    let total = w.saturating_sub(7);
    let needs_date = DATE_TAGS.iter().any(|t| theme.file_format.contains(t));
    let offset = if needs_date { local_offset_secs() } else { 0 };
    let needs_pct = PERCENT_TAGS.iter().any(|t| theme.file_format.contains(t));
    // soma dos tamanhos já conhecidos no diretório atual (sem o "..")
    let dir_total: f64 = if needs_pct {
        app.entries
            .iter()
            .filter(|e| !e.is_parent)
            .filter_map(|e| e.size)
            .map(|s| s as f64)
            .sum()
    } else {
        0.0
    };

    // {OS}, {PType} e {$cava=N} são iguais em todas as linhas
    let format = expand_system(&theme.file_format);
    // largura do {index}: a do maior índice, para alinhar
    let index_w = app.entries.len().saturating_sub(1).to_string().len();

    // todos os nomes com a largura do maior, para as colunas ficarem alinhadas
    let name_w = app
        .entries
        .iter()
        .map(|e| display_name(e).chars().count())
        .max()
        .unwrap_or(0);

    let mut v = Vec::new();
    for row in 0..visible {
        let idx = app.scroll + row;
        let Some(e) = app.entries.get(idx) else { break };
        let cur = if idx == app.selected {
            theme.selected_char
        } else {
            ' '
        };
        let mark = match app.mark_of(&e.path) {
            Some(Mark::Select) => theme.multi_char,
            Some(Mark::Copy) => 'C',
            Some(Mark::Cut) => 'X',
            Some(Mark::Delete) => 'D',
            None => ' ',
        };
        let size = match (e.is_dir, e.size) {
            (_, Some(s)) => fmt_size_with_precision(s, theme.max_float),
            (true, None) => "...".into(),
            _ => String::new(),
        };
        let items = match (e.is_dir, e.items) {
            (true, Some(n)) => lang::tf("ui.items", &[&n]),
            (true, None) => "-".into(),
            _ => String::new(),
        };
        let count = match (e.is_dir && !e.is_parent, e.items) {
            (true, Some(n)) => n.to_string(),
            (true, None) => "-".into(),
            _ => String::new(),
        };
        let (date, time) = if needs_date {
            entry_date_time(e, offset)
        } else {
            Default::default()
        };

        let pct = if needs_pct && !e.is_parent && dir_total > 0.0 {
            e.size.map(|s| s as f64 / dir_total * 100.0)
        } else {
            None
        };

        let vals = RowValues {
            index: format!("{idx:>index_w$}"),
            name: format!("{:<name_w$}", display_name(e)),
            kind: if e.is_dir {
                lang::t("ui.type.folder")
            } else {
                lang::t("ui.type.file")
            }
            .into(),
            hidden: if e.hidden {
                lang::t("ui.hidden.yes")
            } else {
                lang::t("ui.hidden.no")
            }
            .into(),
            size,
            items,
            count,
            date,
            time,
            percent: pct.map(fmt_percent).unwrap_or_default(),
            bar: make_bar(pct, theme.bar_width, theme.bar_fill, theme.bar_empty),
        };
        let line = format!(
            "| {}{} {} |",
            cur,
            mark,
            render_row(&format, &vals, total)
        );
        v.push((line, idx == app.selected));
    }
    v
}
