//! Executa o Config.lua e transforma a tabela `Config` em keys de texto.

use std::collections::BTreeMap;
use std::path::Path;

use mlua::{Lua, Table, Value};

use super::names;

/// (seção, key) em minúsculas -> valor.
pub(super) type Data = BTreeMap<(String, String), String>;

/// Biblioteca embutida no binário, entregue pelo `require("AEClib")`.
const AECLIB: &str = include_str!("../assents/AEClib.lua");

/// Roda `source`. `dir` permite `require` de outros arquivos da pasta do config.
pub(super) fn load(source: &str, dir: Option<&Path>) -> Result<Data, String> {
    run(source, dir).map_err(|e| e.to_string())
}

fn run(source: &str, dir: Option<&Path>) -> mlua::Result<Data> {
    let lua = Lua::new();
    let package: Table = lua.globals().get("package")?;

    if let Some(dir) = dir {
        let old: String = package.get("path")?;
        let dir = dir.display();
        package.set("path", format!("{dir}/?.lua;{old}"))?;
    }

    let aec: Table = lua.load(AECLIB).set_name("@AEClib.lua").eval()?;
    let loaded: Table = package.get("loaded")?;
    loaded.set("AEClib", &aec)?;

    // BOM do Bloco de Notas quebraria o parser do Lua
    let source = source.trim_start_matches('\u{FEFF}');
    lua.load(source).set_name("@Config.lua").exec()?;

    let config: Table = aec.get("Config")?;
    let mut data = Data::new();
    for pair in config.pairs::<String, Value>() {
        let (key, value) = pair?;
        if let Value::Table(table) = value {
            for inner in table.pairs::<String, Value>() {
                let (inner_key, inner_value) = inner?;
                if let Some(text) = to_text(&inner_value) {
                    data.insert(names::from_lua(Some(&key), &inner_key), text);
                }
            }
        } else if let Some(text) = to_text(&value) {
            data.insert(names::from_lua(None, &key), text);
        }
    }
    Ok(data)
}

fn to_text(value: &Value) -> Option<String> {
    match value {
        Value::Boolean(b) => Some(if *b { "1" } else { "0" }.to_string()),
        Value::Integer(n) => Some(n.to_string()),
        // 2.0 vira "2", para `get_as::<u8>` continuar funcionando
        Value::Number(n) => Some(n.to_string()),
        Value::String(s) => s.to_str().ok().map(|s| rgb_to_hex(&s)),
        _ => None,
    }
}

/// `RGB=r,g,b` e `RGBA=r,g,b,a` (da AEClib) -> `#rrggbb`. O alfa é ignorado.
fn rgb_to_hex(text: &str) -> String {
    let Some(list) = text
        .strip_prefix("RGB=")
        .or_else(|| text.strip_prefix("RGBA="))
    else {
        return text.to_string();
    };
    let parts: Vec<u8> = list.split(',').filter_map(|p| p.parse().ok()).collect();
    match parts[..] {
        [r, g, b, ..] => format!("#{r:02x}{g:02x}{b:02x}"),
        _ => text.to_string(),
    }
}
