//! Funções pequenas de apoio (formatação, caminhos). Não dependem de nenhum outro módulo.

use std::{
    env,
    path::{MAIN_SEPARATOR, Path, PathBuf},
};

pub fn fmt_size(b: u64) -> String {
    const U: [&str; 5] = ["b", "kb", "mb", "gb", "tb"];
    if b < 1024 {
        return format!("{}b", b);
    }
    let mut v = b as f64;
    let mut i = 0;
    while v >= 1024.0 && i < 4 {
        v /= 1024.0;
        i += 1;
    }
    let s = format!("{:.2}", v);
    let s = s.trim_end_matches('0').trim_end_matches('.');
    format!("{}{}", s, U[i])
}

/// Corta/preenche para exatamente `w` colunas (contando caracteres).
pub fn fit(s: &str, w: usize) -> String {
    let n = s.chars().count();
    if n <= w {
        format!("{}{}", s, " ".repeat(w - n))
    } else {
        let t: String = s.chars().take(w.saturating_sub(1)).collect();
        format!("{}~", t)
    }
}

/// Mantém o FINAL do texto (bom para caminhos): "~...fim".
pub fn trunc_start(s: &str, w: usize) -> String {
    let n = s.chars().count();
    if n <= w {
        s.to_string()
    } else if w == 0 {
        String::new()
    } else {
        let tail: String = s.chars().skip(n - (w - 1)).collect();
        format!("~{}", tail)
    }
}

/// Encurta o caminho: todas as pastas, menos a última, viram a inicial.
/// C:\Users\lua  ->  C:\U\lua      /home/lua/docs  ->  /h/l/docs
pub fn short_path(p: &Path) -> String {
    let s = p.display().to_string();
    let parts: Vec<&str> = s.split(MAIN_SEPARATOR).collect();
    let last = parts.len().saturating_sub(1);
    let out: Vec<String> = parts
        .iter()
        .enumerate()
        .map(|(i, part)| {
            if i == last || part.is_empty() || part.ends_with(':') {
                part.to_string()
            } else if part.starts_with('.') {
                part.chars().take(2).collect()
            } else {
                part.chars().take(1).collect()
            }
        })
        .collect();
    out.join(&MAIN_SEPARATOR.to_string())
}

/// Remove o prefixo \\?\ que o canonicalize devolve no Windows.
pub fn clean_path(p: PathBuf) -> PathBuf {
    let s = p.to_string_lossy().to_string();
    match s.strip_prefix(r"\\?\") {
        Some(rest) => PathBuf::from(rest),
        None => p,
    }
}

/// Procura um programa no PATH (no Windows tenta .exe/.cmd/.bat).
pub fn find_in_path(name: &str) -> Option<PathBuf> {
    let paths = env::var_os("PATH")?;
    let exts: &[&str] = if cfg!(windows) {
        &["", ".exe", ".cmd", ".bat"]
    } else {
        &[""]
    };
    for dir in env::split_paths(&paths) {
        for ext in exts {
            let cand = dir.join(format!("{}{}", name, ext));
            if cand.is_file() {
                return Some(cand);
            }
        }
    }
    None
}
