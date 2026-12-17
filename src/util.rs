//! Funções pequenas de apoio (formatação, caminhos). Não dependem de nenhum outro módulo.

use std::{
    env,
    path::{MAIN_SEPARATOR, Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

pub fn fmt_size(b: u64) -> String {
    fmt_size_with_precision(b, 2)
}

pub fn fmt_size_with_precision(b: u64, decimals: usize) -> String {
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
    let s = format!("{:.*}", decimals.min(8), v);
    let s = if decimals > 0 {
        s.trim_end_matches('0').trim_end_matches('.')
    } else {
        s.as_str()
    };
    format!("{}{}", s, U[i])
}

/// Ajusta separadores de caminho conforme `General.Mode` (`sys`, `linux`/`/`, `windows`/`\`).
pub fn format_path_mode(path: &str, mode: &str) -> String {
    match mode.trim().to_ascii_lowercase().as_str() {
        "linux" | "/" => path.replace('\\', "/"),
        "windows" | "\\" => path.replace('/', "\\"),
        _ => path.to_string(),
    }
}

/// Converte `#RRGGBB` ou `#RGB` em `(r, g, b)`.
pub fn parse_hex_color(raw: &str) -> Option<(u8, u8, u8)> {
    let hex = raw.trim().strip_prefix('#')?;
    match hex.len() {
        6 => {
            let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
            let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
            let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
            Some((r, g, b))
        }
        3 => {
            let r = u8::from_str_radix(&hex[0..1], 16).ok()?;
            let g = u8::from_str_radix(&hex[1..2], 16).ok()?;
            let b = u8::from_str_radix(&hex[2..3], 16).ok()?;
            Some((r * 17, g * 17, b * 17))
        }
        _ => None,
    }
}

/// Retorna `(YYYY-MM-DD, HH:MM:SS)` em UTC usando apenas `std::time`.
pub fn system_date_time() -> (String, String) {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    let days = secs.div_euclid(86_400);
    let rem = secs.rem_euclid(86_400);

    // Conversão civil a partir de dias Unix (algoritmo de Howard Hinnant)
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = (yoe as i64) + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = y + if m <= 2 { 1 } else { 0 };

    let hh = rem / 3600;
    let mm = (rem % 3600) / 60;
    let ss = rem % 60;
    (
        format!("{:04}-{:02}-{:02}", year, m, d),
        format!("{:02}:{:02}:{:02}", hh, mm, ss),
    )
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
