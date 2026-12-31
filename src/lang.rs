//! Idiomas: lê arquivos `.jsonc` / `.json`, entrega os textos por chave e permite trocar na hora.
//!
//! De onde vêm os idiomas:
//!  - Oficiais:  `src/languages/<nome>.jsonc|.json` (todos vão embutidos no executável).
//!  - De fãs:    todo `.json` / `.jsonc` dentro de
//!                 Linux:   ~/.config/ArtexExplorer/unoficialtranslates/
//!                 Windows: %LOCALAPPDATA%\ArtexExplorer\unoficialtranslates\
//!               Esses sempre aparecem com a etiqueta "(Fan-made)" (a etiqueta é do programa,
//!               o arquivo não consegue tirar). No Config.ini use `Language = fan:<nome do arquivo>`.
//!
//! Formato do arquivo: JSON com comentários (`//`, `/* */`) e vírgula sobrando aceitos.
//! O JSON é "achatado": {"status": {"ok": {"renamed": "x"}}} vira `status.ok.renamed`;
//! listas viram `help.0`, `help.1`... (`lines("help")` devolve todas).
//! Chave que falta no idioma escolhido cai para o enus embutido; se nem lá existir,
//! aparece a própria chave na tela. O menu mostra quanto de cada idioma está traduzido
//! (chaves do enus presentes no arquivo, sem contar `meta.*`).
//!
//! Uso:
//! ```ignore
//! lang::init("enus");                          // uma vez, no começo (cria a pasta de fãs se não existir)
//! lang::t("status.ok.renamed");                // &'static str
//! lang::tf("status.ok.deleted", &[&3]);        // "{}" sequencial ou "{0}", "{1}"
//! lang::set("fan:minha-traducao");             // troca na hora
//! ```

use std::{
    collections::HashMap,
    env,
    fmt::{Display, Write as _},
    fs,
    path::{Path, PathBuf},
    sync::{OnceLock, RwLock},
};

/// Idioma padrão.
pub const DEFAULT_LANG: &str = "ptbr";
/// Etiqueta obrigatória em traduções de fãs.
pub const FAN_TAG: &str = "(Fan-made)";

const FAN_PREFIX: &str = "fan:";
const APP_DIR: &str = "ArtexExplorer";
const FAN_DIR: &str = "Fan_Languages";
const MAX_LABEL: usize = 40;

const EMBED_PTBR: &str = include_str!("languages/ptbr.jsonc");
const EMBED_ENUS: &str = include_str!("languages/enus.jsonc");

/// Idiomas oficiais embutidos no executável: (id, conteúdo).
const EMBEDDED: &[(&str, &str)] = &[
    ("ptbr", EMBED_PTBR),
    ("ptpt", include_str!("languages/ptpt.json")),
    ("enus", EMBED_ENUS),
    ("engb", include_str!("languages/engb.json")),
    ("dede", include_str!("languages/dede.json")),
    ("eses", include_str!("languages/eses.json")),
    ("frfr", include_str!("languages/frfr.json")),
    ("itit", include_str!("languages/itit.json")),
    ("zhcn", include_str!("languages/zhcn.json")),
    ("jajp", include_str!("languages/jajp.json")),
    ("kokr", include_str!("languages/kokr.json")),
    ("ruru", include_str!("languages/ruru.json")),
    ("plpl", include_str!("languages/plpl.json")),
];

// ============================================================ API pública

struct Lang {
    id: String,
    label: String,
    map: HashMap<String, String>,
}

/// Item da lista de idiomas (para o menu).
pub struct LangInfo {
    /// "ptbr", "enus" ou "fan:<arquivo>"
    pub id: String,
    /// Nome para mostrar; em traduções de fãs já vem com "(Fan-made)".
    pub label: String,
    
    // pub fan: bool,
}

static CURRENT: RwLock<Option<&'static Lang>> = RwLock::new(None);
static FALLBACK: OnceLock<HashMap<String, String>> = OnceLock::new();

/// Carrega o idioma no início do programa. Cria a pasta de traduções de fãs se não existir.
/// Devolve `Some(aviso)` se o idioma pedido falhou e caiu para o padrão.
pub fn init(name: &str) -> Option<String> {
    if let Some(d) = fan_dir() {
        let _ = fs::create_dir_all(d);
    }
    match set(name) {
        Ok(_) => None,
        Err(e) => {
            let _ = set(DEFAULT_LANG);
            Some(format!("{} (using {})", e, DEFAULT_LANG))
        }
    }
}

/// Troca o idioma agora. Relê o arquivo do disco (dá pra editar uma tradução e escolher de novo).
/// Devolve o nome mostrado (com "(Fan-made)" se for o caso) ou o erro.
pub fn set(name: &str) -> Result<String, String> {
    let lang = build(name)?;
    let label = lang.label.clone();
    // `t()` devolve &'static str, então o idioma novo é "vazado" de propósito:
    // alguns KB por troca, e só quando o usuário troca.
    let leaked: &'static Lang = Box::leak(Box::new(lang));
    *CURRENT.write().unwrap_or_else(|e| e.into_inner()) = Some(leaked);
    Ok(label)
}

/// Id do idioma ativo ("ptbr", "enus", "fan:arquivo").
pub fn id() -> &'static str {
    cur().id.as_str()
}

/// Texto da chave (ex.: `"status.ok.renamed"`). Se não existir, devolve a própria chave.
pub fn t(key: &'static str) -> &'static str {
    cur()
        .map
        .get(key)
        .or_else(|| fallback().get(key))
        .map(String::as_str)
        .unwrap_or(key)
}

/// Texto com argumentos. `{}` pega o próximo argumento; `{0}`, `{1}`... escolhem pela posição
/// (útil quando a ordem das palavras muda entre idiomas).
pub fn tf(key: &'static str, args: &[&dyn Display]) -> String {
    let tpl = t(key);
    let mut out = String::with_capacity(tpl.len() + 16);
    let (mut auto, mut last, mut i) = (0usize, 0usize, 0usize);
    let b = tpl.as_bytes();
    while i < b.len() {
        if b[i] == b'{' {
            if let Some(rel) = tpl[i..].find('}') {
                let inner = &tpl[i + 1..i + rel];
                if inner.bytes().all(|c| c.is_ascii_digit()) {
                    let idx = if inner.is_empty() {
                        let k = auto;
                        auto += 1;
                        k
                    } else {
                        inner.parse().unwrap_or(usize::MAX)
                    };
                    out.push_str(&tpl[last..i]);
                    if let Some(a) = args.get(idx) {
                        let _ = write!(out, "{}", a);
                    }
                    last = i + rel + 1;
                    i = last;
                    continue;
                }
            }
        }
        i += 1;
    }
    out.push_str(&tpl[last..]);
    out
}

/// Todas as linhas de uma lista (`help.0`, `help.1`, ...) na ordem.
pub fn lines(prefix: &str) -> Vec<&'static str> {
    let l = cur();
    let mut v = Vec::new();
    for i in 0.. {
        let k = format!("{}.{}", prefix, i);
        match l.map.get(&k).or_else(|| fallback().get(&k)) {
            Some(s) => v.push(s.as_str()),
            None => break,
        }
    }
    v
}

/// Pasta das traduções de fãs (pode não existir ainda).
pub fn fan_dir() -> Option<PathBuf> {
    let base = if cfg!(windows) {
        env::var_os("LOCALAPPDATA").map(PathBuf::from)?
    } else {
        PathBuf::from(env::var_os("HOME")?).join(".config")
    };
    Some(base.join(APP_DIR).join(FAN_DIR))
}

/// Lista os idiomas disponíveis: oficiais primeiro, depois os de fãs (ordem alfabética em cada grupo).
pub fn available() -> Vec<LangInfo> {
    // ---- oficiais
    let mut ids: Vec<String> = EMBEDDED.iter().map(|(id, _)| id.to_string()).collect();
    for dir in official_dirs() {
        for stem in json_stems(&dir) {
            // só nomes já no formato normalizado (ex.: "ptbr", "es", "fr")
            if normalize(&stem) == stem && !ids.contains(&stem) {
                ids.push(stem);
            }
        }
    }
    let mut list: Vec<LangInfo> = ids
        .into_iter()
        .map(|id| {
            let (name, author) = read_official(&id).map(|s| meta_info(&s)).unwrap_or_default();
            let mut label = name.unwrap_or_else(|| id.clone());
            // oficial sem autor: mostra só o nome do idioma
            if let Some(a) = author {
                label = format!("{} - {}", label, a);
            }
            let pct = read_official(&id).map(|s| translated_percent(&s)).unwrap_or(0);
            LangInfo { id, label: format!("{} [{}%]", label, pct)}
        })
        .collect();
    list.sort_by_key(|l| l.label.to_lowercase());

    // ---- de fãs
    let mut fans: Vec<LangInfo> = Vec::new();
    if let Some(dir) = fan_dir() {
        for stem in json_stems(&dir) {
            let (name, author) = read_fan(&stem).map(|s| meta_info(&s)).unwrap_or_default();
            let name = name.unwrap_or_else(|| clean(&stem));
            // fã sem autor: "Fornecedor Desconhecido", no idioma ativo
            let author = author.unwrap_or_else(|| t("menu.Identifier").to_string());
            fans.push(LangInfo {
                id: format!("{}{}", FAN_PREFIX, stem),
                label: format!(
                    "{} {} - {} [{}%]",
                    name,
                    FAN_TAG,
                    author,
                    read_fan(&stem).map(|s| translated_percent(&s)).unwrap_or(0)
                ),
                //fan: true,
            });
        }
    }
    fans.sort_by_key(|l| l.label.to_lowercase());
    list.extend(fans);
    list
}

// ============================================================ internos

fn cur() -> &'static Lang {
    if let Some(l) = *CURRENT.read().unwrap_or_else(|e| e.into_inner()) {
        return l;
    }
    // ninguém chamou init(): sobe o padrão
    let l: &'static Lang = Box::leak(Box::new(build(DEFAULT_LANG).unwrap_or_else(|_| Lang {
        id: DEFAULT_LANG.into(),
        label: DEFAULT_LANG.into(),
        map: HashMap::new(),
    })));
    let mut w = CURRENT.write().unwrap_or_else(|e| e.into_inner());
    *w.get_or_insert(l)
}

fn fallback() -> &'static HashMap<String, String> {
    FALLBACK.get_or_init(|| parse_flat(EMBED_ENUS).unwrap_or_default())
}

fn build(name: &str) -> Result<Lang, String> {
    let name = name.trim();
    let (id, fan, stem, src) = if let Some(stem) = name.strip_prefix(FAN_PREFIX) {
        let stem = stem.trim();
        (format!("{}{}", FAN_PREFIX, stem), true, stem.to_string(), read_fan(stem)?)
    } else {
        let id = normalize(name);
        let src = read_official(&id)?;
        (id.clone(), false, id, src)
    };
    let map = parse_flat(&src).map_err(|e| format!("{}: {}", id, e))?;
    let shown = map
        .get("meta.name")
        .map(|s| clean(s))
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| clean(&stem));
    // a etiqueta é colocada pelo programa: o arquivo da tradução não controla isso
    let label = if fan { format!("{} {}", shown, FAN_TAG) } else { shown };
    Ok(Lang { id, label, map })
}

/// `(meta.name, meta.Identifier)`, limpos e curtos. Vazio ou ausente vira `None`.
fn meta_info(src: &str) -> (Option<String>, Option<String>) {
    let m = parse_flat(src).unwrap_or_default();
    let get = |k: &str| m.get(k).map(|s| clean(s)).filter(|s| !s.is_empty());
    (get("meta.name"), get("meta.Identifier"))
}

/// Porcentagem (0 a 100) das chaves do enus que o arquivo traduz. Arredonda para baixo,
/// então 100 só aparece quando não falta nada. Arquivo inválido = 0.
fn translated_percent(src: &str) -> usize {
    let map = parse_flat(src).unwrap_or_default();
    let (mut total, mut done) = (0, 0);
    for k in fallback().keys().filter(|k| !k.starts_with("meta.")) {
        total += 1;
        if map.get(k).is_some_and(|v| !v.is_empty()) {
            done += 1;
        }
    }
    if total == 0 { 0 } else { done * 100 / total }
}

/// Tira caracteres de controle (um arquivo de fã não pode mandar códigos de terminal)
/// e limita o tamanho.
fn clean(s: &str) -> String {
    s.chars()
        .filter(|c| !c.is_control())
        .take(MAX_LABEL)
        .collect::<String>()
        .trim()
        .to_string()
}

/// "pt-BR.jsonc" -> "ptbr"
fn normalize(name: &str) -> String {
    let n = name.trim();
    let n = n
        .strip_suffix(".jsonc")
        .or_else(|| n.strip_suffix(".json"))
        .unwrap_or(n);
    let n: String = n
        .chars()
        .filter(|c| *c != '-' && *c != '_' && !c.is_whitespace())
        .collect::<String>()
        .to_lowercase();
    if n.is_empty() { DEFAULT_LANG.into() } else { n }
}

/// Idioma oficial: disco primeiro, depois a cópia embutida.
fn read_official(id: &str) -> Result<String, String> {
    for dir in official_dirs() {
        for ext in ["jsonc", "json"] {
            let p = dir.join(format!("{}.{}", id, ext));
            if p.is_file() {
                return fs::read_to_string(&p).map_err(|e| format!("{}: {}", p.display(), e));
            }
        }
    }
    EMBEDDED
        .iter()
        .find(|(k, _)| *k == id)
        .map(|(_, src)| src.to_string())
        .ok_or_else(|| format!("language '{}' not found in src/languages", id))
}

/// Tradução de fã: `<pasta de fãs>/<nome>.jsonc|.json`.
fn read_fan(stem: &str) -> Result<String, String> {
    if stem.is_empty() || stem.contains(|c: char| matches!(c, '/' | '\\' | ':')) || stem.contains("..") {
        return Err(format!("invalid fan translation name '{}'", stem));
    }
    let dir = fan_dir().ok_or("could not locate the fan translations folder")?;
    for ext in ["jsonc", "json"] {
        let p = dir.join(format!("{}.{}", stem, ext));
        if p.is_file() {
            return fs::read_to_string(&p).map_err(|e| format!("{}: {}", p.display(), e));
        }
    }
    Err(format!("fan translation '{}' not found in {}", stem, dir.display()))
}

/// Pastas `src/languages` e `languages` a partir da pasta atual e das pastas do executável
/// (cobre `cargo run` na raiz do projeto e `target/debug/explorer`).
fn official_dirs() -> Vec<PathBuf> {
    let mut bases: Vec<PathBuf> = Vec::new();
    if let Ok(cwd) = env::current_dir() {
        bases.push(cwd);
    }
    if let Ok(exe) = env::current_exe() {
        bases.extend(exe.ancestors().skip(1).take(5).map(|p| p.to_path_buf()));
    }
    let mut v = Vec::new();
    for b in bases {
        v.push(b.join("src").join("languages"));
        v.push(b.join("languages"));
    }
    v
}

/// Nomes (sem extensão) dos `.json` / `.jsonc` de uma pasta.
fn json_stems(dir: &Path) -> Vec<String> {
    let mut v: Vec<String> = Vec::new();
    let Ok(rd) = fs::read_dir(dir) else { return v };
    for e in rd.flatten() {
        let p = e.path();
        if !p.is_file() {
            continue;
        }
        let ext_ok = p
            .extension()
            .and_then(|x| x.to_str())
            .map(|x| x.eq_ignore_ascii_case("json") || x.eq_ignore_ascii_case("jsonc"))
            .unwrap_or(false);
        if !ext_ok {
            continue;
        }
        if let Some(stem) = p.file_stem().and_then(|s| s.to_str()) {
            if !v.iter().any(|x| x == stem) {
                v.push(stem.to_string());
            }
        }
    }
    v.sort();
    v
}

// ============================================================ JSON / JSONC

enum Json {
    Null,
    Lit(String), // número ou booleano, guardado como texto
    Str(String),
    Arr(Vec<Json>),
    Obj(Vec<(String, Json)>),
}

/// Lê o texto JSON/JSONC e devolve o mapa "chave.com.pontos" -> texto.
fn parse_flat(src: &str) -> Result<HashMap<String, String>, String> {
    let mut p = Parser { c: src.chars().collect(), i: 0 };
    let root = p.value()?;
    p.skip()?;
    if p.i < p.c.len() {
        return p.err("texto sobrando depois do JSON");
    }
    let mut map = HashMap::new();
    flatten("", &root, &mut map);
    Ok(map)
}

fn flatten(prefix: &str, v: &Json, out: &mut HashMap<String, String>) {
    let join = |k: &str| {
        if prefix.is_empty() { k.to_string() } else { format!("{}.{}", prefix, k) }
    };
    match v {
        Json::Null => {}
        Json::Lit(s) => {
            out.insert(prefix.to_string(), s.clone());
        }
        Json::Str(s) => {
            // sem caracteres de controle: nada de ESC/códigos de terminal vindos do arquivo
            out.insert(prefix.to_string(), s.chars().filter(|c| !c.is_control()).collect());
        }
        Json::Arr(items) => {
            for (i, it) in items.iter().enumerate() {
                flatten(&join(&i.to_string()), it, out);
            }
        }
        Json::Obj(fields) => {
            for (k, it) in fields {
                flatten(&join(k), it, out);
            }
        }
    }
}

struct Parser {
    c: Vec<char>,
    i: usize,
}

impl Parser {
    fn err<T>(&self, msg: &str) -> Result<T, String> {
        let (mut line, mut col) = (1, 1);
        for &ch in &self.c[..self.i.min(self.c.len())] {
            if ch == '\n' {
                line += 1;
                col = 1;
            } else {
                col += 1;
            }
        }
        Err(format!("{} (line {}, column {})", msg, line, col))
    }

    fn peek(&self) -> Option<char> {
        self.c.get(self.i).copied()
    }

    /// Pula espaços, BOM e comentários.
    fn skip(&mut self) -> Result<(), String> {
        loop {
            match self.peek() {
                Some(ch) if ch.is_whitespace() || ch == '\u{feff}' => self.i += 1,
                Some('/') => match self.c.get(self.i + 1) {
                    Some('/') => {
                        while let Some(ch) = self.peek() {
                            if ch == '\n' {
                                break;
                            }
                            self.i += 1;
                        }
                    }
                    Some('*') => {
                        self.i += 2;
                        loop {
                            match self.peek() {
                                None => return self.err("comentário /* sem fechar"),
                                Some('*') if self.c.get(self.i + 1) == Some(&'/') => {
                                    self.i += 2;
                                    break;
                                }
                                _ => self.i += 1,
                            }
                        }
                    }
                    _ => return self.err("'/' inesperado"),
                },
                _ => return Ok(()),
            }
        }
    }

    fn value(&mut self) -> Result<Json, String> {
        self.skip()?;
        match self.peek() {
            None => self.err("fim do arquivo inesperado"),
            Some('{') => self.object(),
            Some('[') => self.array(),
            Some('"') => Ok(Json::Str(self.string()?)),
            Some(_) => self.literal(),
        }
    }

    fn object(&mut self) -> Result<Json, String> {
        self.i += 1; // {
        let mut fields = Vec::new();
        loop {
            self.skip()?;
            match self.peek() {
                Some('}') => {
                    self.i += 1;
                    return Ok(Json::Obj(fields));
                }
                Some('"') => {}
                _ => return self.err("esperava uma chave entre aspas ou '}'"),
            }
            let key = self.string()?;
            self.skip()?;
            if self.peek() != Some(':') {
                return self.err("esperava ':' depois da chave");
            }
            self.i += 1;
            let val = self.value()?;
            fields.push((key, val));
            self.skip()?;
            match self.peek() {
                Some(',') => self.i += 1, // vírgula sobrando antes do '}' é aceita
                Some('}') => {}
                _ => return self.err("esperava ',' ou '}'"),
            }
        }
    }

    fn array(&mut self) -> Result<Json, String> {
        self.i += 1; // [
        let mut items = Vec::new();
        loop {
            self.skip()?;
            if self.peek() == Some(']') {
                self.i += 1;
                return Ok(Json::Arr(items));
            }
            items.push(self.value()?);
            self.skip()?;
            match self.peek() {
                Some(',') => self.i += 1,
                Some(']') => {}
                _ => return self.err("esperava ',' ou ']'"),
            }
        }
    }

    fn string(&mut self) -> Result<String, String> {
        self.i += 1; // "
        let mut s = String::new();
        loop {
            let Some(ch) = self.peek() else {
                return self.err("texto sem aspas de fechamento");
            };
            self.i += 1;
            match ch {
                '"' => return Ok(s),
                '\\' => {
                    let Some(e) = self.peek() else {
                        return self.err("escape incompleto");
                    };
                    self.i += 1;
                    match e {
                        'n' => s.push('\n'),
                        't' => s.push('\t'),
                        'r' => s.push('\r'),
                        'b' => s.push('\u{8}'),
                        'f' => s.push('\u{c}'),
                        '"' => s.push('"'),
                        '\\' => s.push('\\'),
                        '/' => s.push('/'),
                        'u' => {
                            let hi = self.hex4()?;
                            let cp = if (0xD800..0xDC00).contains(&hi) {
                                // par substituto: \uD83D\uDE00
                                if self.peek() == Some('\\') && self.c.get(self.i + 1) == Some(&'u') {
                                    self.i += 2;
                                    let lo = self.hex4()?;
                                    if (0xDC00..0xE000).contains(&lo) {
                                        0x10000 + ((hi - 0xD800) << 10) + (lo - 0xDC00)
                                    } else {
                                        0xFFFD
                                    }
                                } else {
                                    0xFFFD
                                }
                            } else {
                                hi
                            };
                            s.push(char::from_u32(cp).unwrap_or('\u{FFFD}'));
                        }
                        _ => return self.err("escape inválido (use \\n, \\t, \\\", \\\\, \\uXXXX)"),
                    }
                }
                c => s.push(c),
            }
        }
    }

    fn hex4(&mut self) -> Result<u32, String> {
        let mut n = 0u32;
        for _ in 0..4 {
            let d = self.peek().and_then(|c| c.to_digit(16));
            match d {
                Some(d) => {
                    n = n * 16 + d;
                    self.i += 1;
                }
                None => return self.err("\\u precisa de 4 dígitos hexadecimais"),
            }
        }
        Ok(n)
    }

    /// true / false / null / número
    fn literal(&mut self) -> Result<Json, String> {
        let start = self.i;
        while let Some(ch) = self.peek() {
            if ch == ',' || ch == '}' || ch == ']' || ch == '/' || ch.is_whitespace() {
                break;
            }
            self.i += 1;
        }
        let text: String = self.c[start..self.i].iter().collect();
        match text.as_str() {
            "null" => Ok(Json::Null),
            "true" | "false" => Ok(Json::Lit(text)),
            t if t.parse::<f64>().is_ok() => Ok(Json::Lit(text)),
            _ => {
                self.i = start;
                self.err("valor inválido (textos precisam ficar entre aspas)")
            }
        }
    }
}

// ============================================================ testes

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_jsonc() {
        let m = parse_flat(
            r#"{ // comentário
                "a": { "b": "x\n\u00e9", /* outro */ "c": ["1", "2",], },
                "n": 5,
            }"#,
        )
        .unwrap();
        assert_eq!(m["a.b"], "xé"); // \n é removido (caractere de controle)
        assert_eq!(m["a.c.1"], "2");
        assert_eq!(m["n"], "5");
    }

    #[test]
    fn percent() {
        assert_eq!(translated_percent(EMBED_ENUS), 100);
        assert_eq!(translated_percent("{}"), 0);
        assert!(translated_percent(r#"{"menu": {"run": "x"}}"#) < 100);
    }

    #[test]
    fn all_embedded_files_parse() {
        for (id, src) in EMBEDDED {
            assert!(parse_flat(src).is_ok(), "invalid language file: {}", id);
        }
    }

    #[test]
    fn strips_terminal_escapes() {
        let m = parse_flat(r#"{"x": "a\u001b[31mb"}"#).unwrap();
        assert_eq!(m["x"], "a[31mb");
    }

    #[test]
    fn embedded_files_are_valid_and_have_same_keys() {
        let pt = parse_flat(EMBED_PTBR).unwrap();
        let en = parse_flat(EMBED_ENUS).unwrap();
        for k in pt.keys() {
            assert!(en.contains_key(k), "enus is missing key: {}", k);
        }
        for k in en.keys() {
            assert!(pt.contains_key(k), "ptbr is missing key: {}", k);
        }
    }
}