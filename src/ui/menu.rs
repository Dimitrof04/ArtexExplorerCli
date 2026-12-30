//! Linhas do menu.

use crate::lang;
use crate::menu::Menu;
use crate::util::fit;

use super::system::expand_system;
use super::layout::split_alignment;

fn boxed(text: &str, text_w: usize) -> String {
    format!("| {} |", fit(text, text_w))
}

/// Tags em um item de menu: {index}, {OS}, {PType}, {$cava=N} e <L> <C> <R>.
/// Com as marcas fora de ordem, elas ficam visíveis no próprio item.
fn menu_label(label: &str, index: usize, width: usize) -> String {
    let text = expand_system(label).replace("{index}", &index.to_string());
    let Ok([left, center, right]) = split_alignment(&text) else {
        return text;
    };
    let len = |s: &str| s.chars().count();
    let center = center.trim_end();
    let right_start = width.saturating_sub(len(&right));
    let center_start =
        (width.saturating_sub(len(center)) / 2).min(right_start.saturating_sub(len(center)));
    let mut line = left;
    if !center.is_empty() {
        line = format!("{line:<center_start$}{center}");
    }
    if !right.is_empty() {
        line = format!("{line:<right_start$}{right}");
    }
    line
}

pub(super) fn menu_rows(m: &Menu, inner: usize, selected_char: char) -> Vec<(String, bool)> {
    let tw = inner.saturating_sub(2);
    let mut v = vec![(boxed(&m.title, tw), false), (boxed("", tw), false)];
    for (i, it) in m.items.iter().enumerate() {
        let sel = i == m.sel;
        let line = format!(
            "{} {}. {}",
            if sel { selected_char } else { ' ' },
            i + 1,
            menu_label(&it.label, i, tw.saturating_sub(5 + (i + 1).to_string().len()))
        );
        v.push((boxed(&line, tw), sel));
    }
    v.push((boxed("", tw), false));
    v.push((boxed(lang::t("ui.menu_hint"), tw), false));
    v
}
