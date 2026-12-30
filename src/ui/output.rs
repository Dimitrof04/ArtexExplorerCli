//! Linhas da saída de comandos.

use crate::shell::Output;
use crate::lang;
use crate::util::fit;

pub(super) fn output_rows(o: &Output, inner: usize, visible: usize) -> Vec<(String, bool)> {
    let state = match &o.exit {
        None => lang::t("ui.output.running").to_string(),
        Some(s) => s.clone(),
    };
    let head = format!(" $ {}  [{}]", o.title, state);
    let mut rows = vec![(format!("|{}|", fit(&head, inner)), false)];

    let live = o.live_line();
    let total = o.lines.len() + 1; // +1 = linha em andamento
    let end = total.saturating_sub(o.scroll);
    let start = end.saturating_sub(visible.saturating_sub(1));
    for i in start..end {
        let text = if i < o.lines.len() {
            o.lines[i].as_str()
        } else {
            live.as_str()
        };
        rows.push((format!("|{}|", fit(&format!(" {}", text), inner)), false));
    }
    rows
}
