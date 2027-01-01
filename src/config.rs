//! gerenciador do .config

use std::collections::{BTreeMap, HashMap, HashSet};
use std::env;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

const APP_DIR_NAME: &str = "ArtexExplorer";
const CONFIG_FILE_NAME: &str = "Config.ini";

pub const DEFAULT_CONFIG: &str = include_str!("assents/Config.ini");

#[derive(Debug, Clone)]
pub struct Config {
    path: PathBuf,
    default_content: String,
    data: BTreeMap<String, BTreeMap<String, String>>,
    /// Data de modificação e tamanho do arquivo na última leitura.
    stamp: Option<(SystemTime, u64)>,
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
            stamp: None,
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
    pub fn default_path() -> io::Result<PathBuf> {
        let base_dir = resolve_config_base_dir()?;
        Ok(base_dir.join(APP_DIR_NAME).join(CONFIG_FILE_NAME))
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
            self.stamp = file_stamp(&self.path);
            return Ok(());
        }

        let current_content = fs::read_to_string(&self.path)?;
        let (synced_content, changed) = sync_missing_keys(&current_content, &self.default_content);

        if changed {
            fs::write(&self.path, &synced_content)?;
        }

        self.data = parse_active_values(&synced_content);
        self.stamp = file_stamp(&self.path);
        Ok(())
    }

    /// Relê o `.ini` se ele mudou no disco. Retorna `true` se algum valor mudou.
    ///
    /// Não escreve no arquivo (o usuário pode estar com ele aberto num editor):
    /// keys faltantes são completadas só na memória. Se o arquivo sumir, estiver
    /// vazio ou não puder ser lido, mantém os valores atuais e tenta de novo depois.
    pub fn reload_if_changed(&mut self) -> bool {
        let stamp = file_stamp(&self.path);
        if stamp.is_none() || stamp == self.stamp {
            return false;
        }
        let Ok(content) = fs::read_to_string(&self.path) else {
            return false;
        };
        // vários editores zeram o arquivo antes de gravar o conteúdo novo
        if content.trim().is_empty() {
            return false;
        }

        let (synced, _) = sync_missing_keys(&content, &self.default_content);
        let data = parse_active_values(&synced);
        let changed = data != self.data;
        self.data = data;
        self.stamp = stamp;
        changed
    }

    /// Aplica um tema no Config.ini, mexendo só nas keys que precisam mudar.
    /// Keys que o tema novo não usa, mas que ainda estão com valor de algum tema,
    /// voltam ao padrão. Lista vazia = tema "Default".
    /// O `reload_if_changed` percebe a mudança e atualiza a tela.
    pub fn apply_theme(&self, theme: &[String], all_themes: &[&[String]]) -> io::Result<()> {
        let current = fs::read_to_string(&self.path)?;
        let new = themed_content(&current, &self.default_content, theme, all_themes);
        if new != current {
            fs::write(self.path.with_extension("ini.bak"), &current)?;
            fs::write(&self.path, new)?;
        }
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
}

fn file_stamp(path: &Path) -> Option<(SystemTime, u64)> {
    let meta = fs::metadata(path).ok()?;
    Some((meta.modified().ok()?, meta.len()))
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

/// (seção, key, valor limpo, linha original) de cada key ativa de um tema.
fn theme_entries(lines: &[String]) -> Vec<(DefaultEntry, String)> {
    let mut section_key = String::new();
    let mut section_display = String::new();
    let mut entries = Vec::new();
    for line in lines {
        match classify_line(line) {
            LineKind::Section { normalized, display } => {
                section_key = normalized;
                section_display = display;
            }
            LineKind::ActiveKey { key, value } => entries.push((
                DefaultEntry {
                    section_key: section_key.clone(),
                    section_display: section_display.clone(),
                    key,
                    raw_line: line.clone(),
                },
                clean_value(value),
            )),
            _ => {}
        }
    }
    entries
}

/// Índices das linhas que definem a key: as ativas, ou a comentada (`#Key = v`).
fn find_key(lines: &[String], section: &str, wanted: &str) -> Vec<usize> {
    let mut current = String::new();
    let (mut active, mut commented) = (Vec::new(), Vec::new());
    for (idx, line) in lines.iter().enumerate() {
        match classify_line(line) {
            LineKind::Section { normalized, .. } => current = normalized,
            LineKind::ActiveKey { key, .. } if current == section && key == wanted => {
                active.push(idx)
            }
            LineKind::CommentedKey { key, has_space_after_prefix: false }
                if current == section && key == wanted =>
            {
                commented.push(idx)
            }
            _ => {}
        }
    }
    if active.is_empty() {
        commented.truncate(1);
        commented
    } else {
        active
    }
}

fn active_value(line: &str) -> Option<String> {
    match classify_line(line) {
        LineKind::ActiveKey { value, .. } => Some(clean_value(value)),
        _ => None,
    }
}

/// Coloca uma key que ainda não existe no fim da sua seção (criando a seção se preciso).
fn insert_key(lines: &mut Vec<String>, entry: &DefaultEntry) {
    let mut current = String::new();
    let mut after = None;
    for (idx, line) in lines.iter().enumerate() {
        match classify_line(line) {
            LineKind::Section { normalized, .. } => {
                current = normalized;
                if current == entry.section_key {
                    after = Some(idx);
                }
            }
            LineKind::ActiveKey { .. } | LineKind::CommentedKey { .. }
                if current == entry.section_key =>
            {
                after = Some(idx)
            }
            _ => {}
        }
    }
    match after {
        Some(idx) => lines.insert(idx + 1, entry.raw_line.clone()),
        None => {
            lines.push(String::new());
            lines.push(format!("[{}]", entry.section_display));
            lines.push(entry.raw_line.clone());
        }
    }
}

fn themed_content(
    current: &str,
    default_content: &str,
    theme: &[String],
    all_themes: &[&[String]],
) -> String {
    let eol = if current.contains("\r\n") { "\r\n" } else { "\n" };
    let mut lines: Vec<String> = current.lines().map(str::to_string).collect();
    let wanted = theme_entries(theme);
    let defaults = collect_default_entries(default_content);
    let known: Vec<_> = all_themes.iter().flat_map(|t| theme_entries(t)).collect();
    let same = |a: &DefaultEntry, b: &DefaultEntry| a.section_key == b.section_key && a.key == b.key;

    // 1. limpa o que sobrou do tema anterior
    let mut done: HashSet<(&str, &str)> = HashSet::new();
    for (entry, _) in &known {
        if wanted.iter().any(|(w, _)| same(w, entry))
            || !done.insert((&entry.section_key, &entry.key))
        {
            continue;
        }
        // de trás pra frente, para os índices continuarem válidos
        for idx in find_key(&lines, &entry.section_key, &entry.key).into_iter().rev() {
            let Some(value) = active_value(&lines[idx]) else {
                continue;
            };
            // valor que nenhum tema usa = personalização sua, não toca
            if !known.iter().any(|(k, v)| same(k, entry) && *v == value) {
                continue;
            }
            match defaults.iter().find(|d| same(d, entry)) {
                Some(d) if active_value(&d.raw_line).as_ref() == Some(&value) => {}
                Some(d) => lines[idx] = d.raw_line.clone(),
                None => {
                    lines.remove(idx);
                }
            }
        }
    }

    // 2. aplica só o que está diferente
    for (entry, value) in &wanted {
        let found = find_key(&lines, &entry.section_key, &entry.key);
        if found.is_empty() {
            insert_key(&mut lines, entry);
        }
        for idx in found {
            if active_value(&lines[idx]).as_ref() != Some(value) {
                lines[idx] = entry.raw_line.clone();
            }
        }
    }

    let mut out = lines.join(eol);
    if current.ends_with('\n') {
        out.push_str(eol);
    }
    out
}