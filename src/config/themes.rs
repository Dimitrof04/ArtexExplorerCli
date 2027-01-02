//! Converte as linhas de tema (formato INI do themes.jsonc) em um bloco Lua.

use super::names;

const BEGIN: &str = "-- >>> ArtexTheme (gerado, nao edite)";
const END: &str = "-- <<< ArtexTheme";

/// Linhas `[Secao]` / `key = valor` -> atribuições `Config.X = "valor"`.
pub(super) fn assignments<'a>(lines: impl Iterator<Item = &'a str>) -> Vec<String> {
    let mut section = String::new();
    let mut out = Vec::new();
    for line in lines {
        let line = line.trim_start_matches('\u{FEFF}').trim();
        if let Some(rest) = line.strip_prefix('[') {
            section = rest.split(']').next().unwrap_or("").trim().to_string();
        } else if !line.starts_with(['#', ';'])
            && let Some((key, raw)) = line.split_once('=')
            && let Some(path) = names::to_lua(&section, key.trim())
        {
            out.push(format!("{path} = {}", quote(&clean_value(raw))));
        }
    }
    out
}

/// Troca (ou remove) o bloco de tema no fim do arquivo.
pub(super) fn apply(current: &str, theme: &[String]) -> String {
    let eol = if current.contains("\r\n") { "\r\n" } else { "\n" };
    let mut kept = Vec::new();
    let mut inside = false;
    for line in current.lines() {
        match line.trim() {
            BEGIN => inside = true,
            END if inside => inside = false,
            _ if !inside => kept.push(line.to_string()),
            _ => {}
        }
    }
    while kept.last().is_some_and(|l| l.trim().is_empty()) {
        kept.pop();
    }
    let block = assignments(theme.iter().map(String::as_str));
    if !block.is_empty() {
        kept.push(String::new());
        kept.push(BEGIN.to_string());
        kept.extend(block);
        kept.push(END.to_string());
    }
    kept.join(eol) + eol
}

/// Tira aspas e comentário inline, sem estragar cores como `#000000`.
fn clean_value(raw: &str) -> String {
    let text = raw.trim();
    if let Some(q) = text.chars().next().filter(|&c| c == '"' || c == '\'')
        && let Some(end) = text[1..].find(q)
    {
        return text[1..end + 1].to_string();
    }
    let mut after_space = false;
    for (i, c) in text.char_indices() {
        if after_space && (c == '#' || c == ';') {
            return text[..i].trim_end().to_string();
        }
        after_space = c.is_whitespace();
    }
    text.to_string()
}

fn quote(value: &str) -> String {
    format!("\"{}\"", value.replace('\\', "\\\\").replace('"', "\\\""))
}
