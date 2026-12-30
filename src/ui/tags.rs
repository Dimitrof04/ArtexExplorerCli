//! Tags: {$Intens} e as tags de cada linha de `[File] format`.

/// Valores de uma linha da lista, já como texto.
pub(super) struct RowValues {
    pub(super) index: String,
    pub(super) name: String,
    pub(super) kind: String,
    pub(super) hidden: String,
    pub(super) size: String,
    pub(super) items: String,
    /// Só o número de itens, para `{$Intens + texto}`.
    pub(super) count: String,
    pub(super) date: String,
    pub(super) time: String,
    pub(super) percent: String,
    pub(super) bar: String,
}

/// Tags de `[File] format` que dependem da data do arquivo.
pub(super) const DATE_TAGS: [&str; 7] = ["{date}", "{hh}", "{mn}", "{ss}", "{dd}", "{mm}", "{yy}"];

/// Tags de `[File] format` que dependem do tamanho relativo ao diretório.
pub(super) const PERCENT_TAGS: [&str; 2] = ["{%%}", "{bar}"];

/// `$Intens` -> "30"; `$Intens + presents` -> "30 presents". Sem número, fica vazio.
/// Devolve o texto e a largura da coluna.
pub(super) fn count_tag(tag: &str, count: &str) -> Option<(String, usize)> {
    let (var, word) = match tag.split_once('+') {
        Some((var, word)) => (var.trim(), word.trim()),
        None => (tag.trim(), ""),
    };
    if var != "$Intens" {
        return None;
    }
    let text = if count.is_empty() || word.is_empty() {
        count.to_string()
    } else {
        format!("{count} {word}")
    };
    // 5 dígitos, mais espaço e palavra se houver
    let extra = if word.is_empty() { 0 } else { 1 + word.chars().count() };
    Some((text, 5 + extra))
}

/// Troca `{$Intens}` e `{$Intens + texto}` nas barras.
pub(super) fn expand_count(template: &str, count: &str) -> String {
    let mut text = template.to_string();
    let mut from = 0;
    while let Some(pos) = text[from..].find("{$Intens") {
        let open = from + pos;
        let Some(len) = text[open..].find('}') else {
            break;
        };
        let close = open + len;
        match count_tag(&text[open + 1..close], count) {
            Some((value, _)) => {
                text.replace_range(open..=close, &value);
                from = open + value.len();
            }
            None => from = close + 1,
        }
    }
    text
}

/// Resolve uma tag de linha. Tags: index, fname, type, hidden, size, intens, date, hh, mn, ss, dd, mm, yy, %%, bar.
pub(super) fn row_tag<'a>(tag: &str, v: &'a RowValues) -> Option<(&'a str, Option<usize>)> {
    Some(match tag {
        "index" => (v.index.as_str(), Some(v.index.chars().count())),
        "Fname" => (v.name.as_str(), None),
        "type" => (v.kind.as_str(), Some(8)),
        "hidden" => (v.hidden.as_str(), Some(8)),
        "size" => (v.size.as_str(), Some(10)),
        "Intens" => (v.items.as_str(), Some(10)),
        "date" => (v.date.as_str(), Some(10)),
        "hh" => (v.time.split(':').next().unwrap_or(""), Some(2)),
        "mn" => (v.time.split(':').nth(1).unwrap_or(""), Some(2)),
        "ss" => (v.time.split(':').nth(2).unwrap_or(""), Some(2)),
        "%%" => (v.percent.as_str(), Some(5)),
        "bar" => (v.bar.as_str(), Some(v.bar.chars().count())),
        "dd" => (v.date.split('-').nth(2).unwrap_or(""), Some(2)),
        "mm" => (v.date.split('-').nth(1).unwrap_or(""), Some(2)),
        "yy" => (v.date.split('-').next().unwrap_or(""), Some(4)),
        _ => return None,
    })
}
