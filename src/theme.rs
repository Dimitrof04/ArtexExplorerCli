//! Temas embutidos (src/assents/themes.jsonc).

use std::sync::OnceLock;

use serde_json::{Map, Value};

const THEMES_FILE: &str = include_str!("assents/themes.jsonc");

pub struct Theme {
    pub category: String,
    pub name: String,
    pub lines: Vec<String>,
}

/// Todos os temas, na ordem do arquivo.
pub fn all() -> &'static [Theme] {
    static THEMES: OnceLock<Vec<Theme>> = OnceLock::new();
    THEMES.get_or_init(|| load(THEMES_FILE).expect("themes.jsonc inválido"))
}

pub fn find(name: &str) -> Option<&'static Theme> {
    all().iter().find(|t| t.name.eq_ignore_ascii_case(name.trim()))
}

pub fn categories() -> Vec<&'static str> {
    let mut list: Vec<&str> = all().iter().map(|t| t.category.as_str()).collect();
    list.dedup();
    list
}

fn load(text: &str) -> serde_json::Result<Vec<Theme>> {
    // duas passadas: primeiro os comentários, depois as vírgulas sobrando
    let clean = strip(&strip(text, false), true);
    let root: Map<String, Value> = serde_json::from_str(&clean)?;
    let mut themes = Vec::new();
    for (category, group) in root {
        let group: Map<String, Value> = serde_json::from_value(group)?;
        for (name, lines) in group {
            themes.push(Theme {
                category: category.clone(),
                name,
                lines: serde_json::from_value(lines)?,
            });
        }
    }
    Ok(themes)
}

/// Remove comentários `//` (ou vírgulas antes de `}`/`]`) fora de strings.
fn strip(text: &str, commas: bool) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    let (mut in_str, mut escaped) = (false, false);
    while let Some(c) = chars.next() {
        if in_str {
            out.push(c);
            if escaped {
                escaped = false;
            } else if c == '\\' {
                escaped = true;
            } else if c == '"' {
                in_str = false;
            }
            continue;
        }
        if !commas && c == '/' && chars.peek() == Some(&'/') {
            while chars.next_if(|&n| n != '\n').is_some() {}
            continue;
        }
        if commas && c == ',' {
            let next = chars.clone().find(|n| !n.is_whitespace());
            if matches!(next, Some('}' | ']')) {
                continue;
            }
        }
        in_str = c == '"';
        out.push(c);
    }
    out
}