//! gerenciador do .config

use std::collections::{BTreeMap, HashMap, HashSet};
use std::env;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

const APP_DIR_NAME: &str = "artexconfigexplorer";
const CONFIG_FILE_NAME: &str = "Config.ini";

pub const DEFAULT_CONFIG: &str = include_str!("assents/Config.ini");

#[derive(Debug, Clone)]
pub struct Config {
    path: PathBuf,
    default_content: String,
    data: BTreeMap<String, BTreeMap<String, String>>,
}

impl Config {
    /// Cria uma instância apontando para um caminho específico usando o Config.ini padrão embutido.
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self::with_default(path, DEFAULT_CONFIG)
    }

    /// Cria uma instância com caminho e conteúdo padrão customizados.
    pub fn with_default(path: impl Into<PathBuf>, default_content: impl Into<String>) -> Self {
        Self {
            path: path.into(),
            default_content: default_content.into(),
            data: BTreeMap::new(),
        }
    }

    /// Resolve o caminho padrão do SO, cria/sincroniza o Config.ini e já retorna carregado.
    pub fn init() -> io::Result<Self> {
        let path = Self::default_path()?;
        let mut cfg = Self::new(path);
        cfg.loadconfig()?;
        Ok(cfg)
    }

    /// Caminho padrão do Config.ini:
    /// - Windows: `%LOCALAPPDATA%\artexconfigexplorer\Config.ini`
    /// - Linux/Unix: `$XDG_CONFIG_HOME/artexconfigexplorer/Config.ini` ou `~/.config/artexconfigexplorer/Config.ini`
    pub fn default_path() -> io::Result<PathBuf> {
        let base_dir = resolve_config_base_dir()?;
        Ok(base_dir.join(APP_DIR_NAME).join(CONFIG_FILE_NAME))
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Carrega o arquivo `.ini`:
    /// - Se a pasta ou o arquivo não existir, gera usando `src/assents/Config.ini`.
    /// - Se já existir, adiciona automaticamente as keys faltantes do arquivo padrão
    ///   (keys comentadas com `#` ou `;` são tratadas como existentes).
    pub fn loadconfig(&mut self) -> io::Result<()> {
        if !self.path.exists() {
            if let Some(parent) = self.path.parent()
                && !parent.as_os_str().is_empty()
            {
                fs::create_dir_all(parent)?;
            }
            fs::write(&self.path, &self.default_content)?;
            self.data = parse_active_values(&self.default_content);
            return Ok(());
        }

        let current_content = fs::read_to_string(&self.path)?;
        let (synced_content, changed) = sync_missing_keys(&current_content, &self.default_content);

        if changed {
            fs::write(&self.path, &synced_content)?;
        }

        self.data = parse_active_values(&synced_content);
        Ok(())
    }

    /// Retorna o valor ativo de uma key na seção informada (case-insensitive).
    /// Keys comentadas retornam `None`. Use `""` para keys fora de seção.
    pub fn getconfig(&self, section: &str, key: &str) -> Option<&str> {
        let sec = section.trim().to_ascii_lowercase();
        let k = key.trim().to_ascii_lowercase();
        self.data.get(&sec)?.get(&k).map(String::as_str)
    }

    /// Retorna o valor da key ou `fallback` caso não exista (ou esteja comentada).
    pub fn get_or<'a>(&'a self, section: &str, key: &str, fallback: &'a str) -> &'a str {
        self.getconfig(section, key).unwrap_or(fallback)
    }

    /// Faz o parse do valor para o tipo desejado (ex: `i32`, `u64`, `char`, `bool`).
    pub fn get_as<T: std::str::FromStr>(&self, section: &str, key: &str) -> Option<T> {
        self.getconfig(section, key).and_then(|v| v.parse::<T>().ok())
    }

    /// Retorna todas as keys ativas de uma seção.
    pub fn section(&self, section: &str) -> Option<&BTreeMap<String, String>> {
        let sec = section.trim().to_ascii_lowercase();
        self.data.get(&sec)
    }
}

fn resolve_config_base_dir() -> io::Result<PathBuf> {
    #[cfg(target_os = "windows")]
    {
        if let Some(local_data) = env::var_os("LOCALAPPDATA").filter(|v| !v.is_empty()) {
            return Ok(PathBuf::from(local_data));
        }
        if let Some(profile) = env::var_os("USERPROFILE").filter(|v| !v.is_empty()) {
            return Ok(PathBuf::from(profile).join("AppData").join("Local"));
        }
        Err(io::Error::new(
            io::ErrorKind::NotFound,
            "Nao foi possivel localizar LOCALAPPDATA ou USERPROFILE",
        ))
    }

    #[cfg(not(target_os = "windows"))]
    {
        if let Some(xdg) = env::var_os("XDG_CONFIG_HOME").filter(|v| !v.is_empty()) {
            return Ok(PathBuf::from(xdg));
        }
        if let Some(home) = env::var_os("HOME").filter(|v| !v.is_empty()) {
            return Ok(PathBuf::from(home).join(".config"));
        }
        Err(io::Error::new(
            io::ErrorKind::NotFound,
            "Nao foi possivel localizar XDG_CONFIG_HOME ou HOME",
        ))
    }
}

struct DefaultEntry {
    section_key: String,
    section_display: String,
    key: String,
    raw_line: String,
}

enum LineKind<'a> {
    Section { normalized: String, display: String },
    ActiveKey { key: String, value: &'a str },
    CommentedKey { key: String, has_space_after_prefix: bool },
    Other,
}

fn is_valid_key(key: &str) -> bool {
    !key.is_empty()
        && key
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.'))
}

fn parse_section_header(line: &str) -> Option<String> {
    let trimmed = line.trim_start_matches('\u{FEFF}').trim();
    if !trimmed.starts_with('[') {
        return None;
    }
    let end = trimmed.find(']')?;
    let after = trimmed[end + 1..].trim();
    if !after.is_empty() && !after.starts_with('#') && !after.starts_with(';') {
        return None;
    }
    let name = trimmed[1..end].trim();
    if name.is_empty() {
        return None;
    }
    Some(name.to_string())
}

fn classify_line(line: &str) -> LineKind<'_> {
    let clean = line.trim_start_matches('\u{FEFF}');
    if let Some(display) = parse_section_header(clean) {
        return LineKind::Section {
            normalized: display.to_ascii_lowercase(),
            display,
        };
    }

    let trimmed = clean.trim();
    if trimmed.is_empty() {
        return LineKind::Other;
    }

    if trimmed.starts_with('#') || trimmed.starts_with(';') {
        let after_marker = &trimmed[1..];
        let has_space_after_prefix = after_marker
            .chars()
            .next()
            .is_some_and(char::is_whitespace);
        let uncommented = after_marker.trim_start_matches(['#', ';', ' ', '\t']);
        if let Some((raw_key, _)) = uncommented.split_once('=') {
            let key = raw_key.trim();
            if is_valid_key(key) {
                return LineKind::CommentedKey {
                    key: key.to_ascii_lowercase(),
                    has_space_after_prefix,
                };
            }
        }
        return LineKind::Other;
    }

    if let Some((raw_key, raw_val)) = trimmed.split_once('=') {
        let key = raw_key.trim();
        if !key.is_empty() {
            return LineKind::ActiveKey {
                key: key.to_ascii_lowercase(),
                value: raw_val,
            };
        }
    }

    LineKind::Other
}

fn clean_value(raw_val: &str) -> String {
    let trimmed = raw_val.trim();
    if let Some(quote) = trimmed.chars().next().filter(|&c| c == '"' || c == '\'') {
        let rest = &trimmed[quote.len_utf8()..];
        if let Some(end_idx) = rest.find(quote) {
            return rest[..end_idx].to_string();
        }
    }

    // Remove comentários inline precedidos por espaço (preserva valores hex tipo #000000)
    let mut prev_ws = false;
    for (idx, ch) in trimmed.char_indices() {
        if prev_ws && (ch == '#' || ch == ';') {
            return trimmed[..idx].trim_end().to_string();
        }
        prev_ws = ch.is_whitespace();
    }

    trimmed.to_string()
}

fn parse_active_values(content: &str) -> BTreeMap<String, BTreeMap<String, String>> {
    let mut map: BTreeMap<String, BTreeMap<String, String>> = BTreeMap::new();
    let mut current_section = String::new();

    for line in content.lines() {
        match classify_line(line) {
            LineKind::Section { normalized, .. } => current_section = normalized,
            LineKind::ActiveKey { key, value } => {
                map.entry(current_section.clone())
                    .or_default()
                    .insert(key, clean_value(value));
            }
            LineKind::CommentedKey { .. } | LineKind::Other => {}
        }
    }

    map
}

fn collect_default_entries(default_content: &str) -> Vec<DefaultEntry> {
    let mut entries = Vec::new();
    let mut section_key = String::new();
    let mut section_display = String::new();

    for line in default_content.lines() {
        match classify_line(line) {
            LineKind::Section { normalized, display } => {
                section_key = normalized;
                section_display = display;
            }
            LineKind::ActiveKey { key, .. } => {
                entries.push(DefaultEntry {
                    section_key: section_key.clone(),
                    section_display: section_display.clone(),
                    key,
                    raw_line: line.trim_end_matches('\r').to_string(),
                });
            }
            // No arquivo padrão, `#Key = val` (sem espaço após `#`/`;`) é uma key comentada;
            // `# Texto = ...` (com espaço) é tratado como comentário explicativo.
            LineKind::CommentedKey {
                key,
                has_space_after_prefix: false,
            } => {
                entries.push(DefaultEntry {
                    section_key: section_key.clone(),
                    section_display: section_display.clone(),
                    key,
                    raw_line: line.trim_end_matches('\r').to_string(),
                });
            }
            LineKind::CommentedKey { .. } | LineKind::Other => {}
        }
    }

    entries
}

fn sync_missing_keys(current_content: &str, default_content: &str) -> (String, bool) {
    let line_ending = if current_content.contains("\r\n") {
        "\r\n"
    } else {
        "\n"
    };
    let had_trailing_newline = current_content.ends_with('\n');

    let mut lines: Vec<String> = current_content
        .lines()
        .map(|l| l.trim_end_matches('\r').to_string())
        .collect();

    let mut existing_keys: HashSet<(String, String)> = HashSet::new();
    let mut section_insert_idx: HashMap<String, usize> = HashMap::new();
    let mut current_section = String::new();

    for (idx, line) in lines.iter().enumerate() {
        match classify_line(line) {
            LineKind::Section { normalized, .. } => {
                current_section = normalized.clone();
                section_insert_idx.insert(normalized, idx);
            }
            LineKind::ActiveKey { key, .. } | LineKind::CommentedKey { key, .. } => {
                existing_keys.insert((current_section.clone(), key));
                section_insert_idx.insert(current_section.clone(), idx);
            }
            LineKind::Other => {}
        }
    }

    let default_entries = collect_default_entries(default_content);
    let mut insertions_after: HashMap<usize, Vec<String>> = HashMap::new();
    let mut global_prepend: Vec<String> = Vec::new();
    let mut new_sections_order: Vec<(String, String)> = Vec::new();
    let mut new_sections_lines: HashMap<String, Vec<String>> = HashMap::new();
    let mut changed = false;

    for entry in default_entries {
        if existing_keys.contains(&(entry.section_key.clone(), entry.key.clone())) {
            continue;
        }
        existing_keys.insert((entry.section_key.clone(), entry.key.clone()));
        changed = true;

        if let Some(&insert_idx) = section_insert_idx.get(&entry.section_key) {
            insertions_after
                .entry(insert_idx)
                .or_default()
                .push(entry.raw_line);
        } else if entry.section_key.is_empty() {
            global_prepend.push(entry.raw_line);
        } else {
            if !new_sections_lines.contains_key(&entry.section_key) {
                new_sections_order.push((entry.section_key.clone(), entry.section_display.clone()));
            }
            new_sections_lines
                .entry(entry.section_key)
                .or_default()
                .push(entry.raw_line);
        }
    }

    if !changed {
        return (current_content.to_string(), false);
    }

    let mut result: Vec<String> = Vec::with_capacity(lines.len() + 16);
    if !global_prepend.is_empty() {
        result.extend(global_prepend);
        if !lines.is_empty() && !lines[0].trim().is_empty() {
            result.push(String::new());
        }
    }

    for (idx, line) in lines.drain(..).enumerate() {
        result.push(line);
        if let Some(extra) = insertions_after.remove(&idx) {
            result.extend(extra);
        }
    }

    for (sec_key, sec_display) in new_sections_order {
        if let Some(sec_lines) = new_sections_lines.remove(&sec_key) {
            if !result.is_empty() && !result.last().unwrap().trim().is_empty() {
                result.push(String::new());
            }
            result.push(format!("[{sec_display}]"));
            result.extend(sec_lines);
        }
    }

    let mut out = result.join(line_ending);
    if had_trailing_newline || !out.is_empty() {
        out.push_str(line_ending);
    }
    (out, true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_config_path(name: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        env::temp_dir()
            .join(format!("artex_ini_test_{name}_{nanos}"))
            .join(APP_DIR_NAME)
            .join(CONFIG_FILE_NAME)
    }

    #[test]
    fn creates_missing_dir_and_file_from_repo_default() {
        let path = temp_config_path("create");
        let root = path.parent().unwrap().parent().unwrap().to_path_buf();
        assert!(!path.exists());

        let mut cfg = Config::new(&path);
        cfg.loadconfig().unwrap();

        assert!(path.exists());
        assert_eq!(fs::read_to_string(&path).unwrap(), DEFAULT_CONFIG);
        assert_eq!(cfg.get_as::<u32>("General", "Maxfloat"), Some(2));
        assert_eq!(cfg.getconfig("General", "DefaultOpen"), None);
        assert_eq!(cfg.getconfig("General", "Mode"), Some("sys"));
        assert_eq!(cfg.getconfig("TopBar", "Left"), Some("{path}"));
        assert_eq!(cfg.getconfig("TopBar", "Right"), Some("{min}/{total}"));
        assert_eq!(cfg.getconfig("Normal", "Background"), Some("#000000"));
        assert_eq!(cfg.getconfig("Selected", "TextColor"), Some("#000000"));
        assert_eq!(
            cfg.getconfig("Disk", "format"),
            Some("{path} {label} {free}/{total}")
        );

        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn commented_keys_are_treated_as_existing_and_missing_keys_are_added() {
        let path = temp_config_path("sync");
        let root = path.parent().unwrap().parent().unwrap().to_path_buf();
        fs::create_dir_all(path.parent().unwrap()).unwrap();

        // Usuário comentou `Mode` (com espaço) e `DefaultOpen` (sem espaço), e removeu `ShowKeys` e `[Disk]`.
        let existing = "\
[General]
Maxfloat = 3
#DefaultOpen = 1
# Mode = linux
Corner = *
selected = >
AutoRefresh = 1000

[TopBar]
Left = \"{path}\"
#Center = \"meio\"
Right = \"{min}/{total}\"

[BottomBar]
#Left = \"\"
#Center = \"\"
#Right = \"\"

[Normal]
Background = #111111
TextColor = #eeeeee

[Selected]
Background = #eeeeee
TextColor = #111111
";
        fs::write(&path, existing).unwrap();

        let mut cfg = Config::new(&path);
        cfg.loadconfig().unwrap();

        let updated = fs::read_to_string(&path).unwrap();
        // `Mode`, `DefaultOpen` e `Center` já existiam comentadas: não devem duplicar
        assert_eq!(updated.matches("Mode =").count(), 1);
        assert_eq!(updated.matches("DefaultOpen =").count(), 1);
        assert_eq!(updated.matches("Center =").count(), 2); // TopBar + BottomBar
        // Comentário explicativo `# Folder = ...` do padrão não deve ser tratado como key
        assert!(!updated.contains("# Folder ="));

        // Keys comentadas continuam desativadas na leitura
        assert_eq!(cfg.getconfig("General", "Mode"), None);
        assert_eq!(cfg.getconfig("General", "DefaultOpen"), None);
        // Valores do usuário preservados
        assert_eq!(cfg.get_as::<u32>("General", "Maxfloat"), Some(3));
        assert_eq!(cfg.getconfig("Normal", "Background"), Some("#111111"));
        // Keys e seções faltantes foram adicionadas do Config.ini padrão
        assert_eq!(cfg.get_as::<u32>("General", "ShowKeys"), Some(1));
        assert_eq!(
            cfg.getconfig("Disk", "format"),
            Some("{path} {label} {free}/{total}")
        );

        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn resolves_default_path_for_current_os() {
        let path = Config::default_path().unwrap();
        assert!(path.ends_with(Path::new(APP_DIR_NAME).join(CONFIG_FILE_NAME)));
    }
}
