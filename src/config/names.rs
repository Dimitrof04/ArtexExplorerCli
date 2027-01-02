//! Tradução entre (seção, key) usados no programa/temas e os nomes no Lua.

/// Tabelas do Lua: (seção antiga, nome em `Config`).
const TABLES: &[(&str, &str)] = &[
    ("topbar", "TopBar"),
    ("bottombar", "BottomBar"),
    ("normal", "Unselected"),
    ("selected", "Selected"),
];

/// Keys soltas em `Config`: (seção, key antiga, nome no Lua).
const FIELDS: &[(&str, &str, &str)] = &[
    ("general", "maxfloat", "MaxFloat"),
    ("general", "defaultopen", "DefaultOpen"),
    ("general", "mode", "Mode"),
    ("general", "corner", "Corner"),
    ("general", "selected", "SelectedFile"),
    ("general", "multpliselected", "MultiSelected"),
    ("general", "showkeys", "ShowKeys"),
    ("general", "barfill", "BarFill"),
    ("general", "barempty", "BarEmpty"),
    ("general", "barwidth", "BarWidth"),
    ("general", "language", "Language"),
    ("general", "dps", "DPS"),
    ("general", "autorefresh", "AutoRefresh"),
    ("general", "terminaltransparancy", "TerminalTransparency"),
    ("general", "closepath", "ClosePath"),
    ("general", "inlinemode", "InlineMode"),
    ("general", "suggestionsmenu", "SuggestionsMenu"),
    ("general", "cache", "Cache"),
    ("general", "artexcoloroutput", "ArtexColorOutput"),
    ("disk", "format", "DiskFormat"),
    ("file", "format", "FileFormat"),
];

/// Nome no Lua (ex: `TopBar`, `Left`) -> (seção, key) em minúsculas.
pub(super) fn from_lua(table: Option<&str>, key: &str) -> (String, String) {
    let key_low = key.to_ascii_lowercase();
    if let Some(table) = table {
        let section = TABLES
            .iter()
            .find(|(_, lua)| lua.eq_ignore_ascii_case(table))
            .map_or_else(|| table.to_ascii_lowercase(), |(s, _)| s.to_string());
        return (section, key_low);
    }
    match FIELDS.iter().find(|(_, _, lua)| lua.eq_ignore_ascii_case(key)) {
        Some((s, k, _)) => (s.to_string(), k.to_string()),
        None => ("general".into(), key_low),
    }
}

/// (seção, key) antigos -> caminho no Lua, ex: `Config.Unselected.TextColor`.
pub(super) fn to_lua(section: &str, key: &str) -> Option<String> {
    let section = section.to_ascii_lowercase();
    let mut key_low = key.to_ascii_lowercase();
    if key_low == "terminaltransparency" {
        key_low = "terminaltransparancy".into();
    }
    if let Some((_, _, lua)) = FIELDS.iter().find(|(s, k, _)| *s == section && *k == key_low) {
        return Some(format!("Config.{lua}"));
    }
    let (_, table) = TABLES.iter().find(|(s, _)| *s == section)?;
    let field = ["Left", "Center", "Right", "Background", "TextColor"]
        .into_iter()
        .find(|f| f.eq_ignore_ascii_case(&key_low))?;
    Some(format!("Config.{table}.{field}"))
}
