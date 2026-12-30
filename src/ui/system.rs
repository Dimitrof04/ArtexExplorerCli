//! Tags {OS} e {PType}, e a expansão das tags de sistema.

use std::{env, fs};
use std::sync::OnceLock;

use crate::config::Config;

use super::cava::{CAVA_MAX_BARS, cava_bars};

/// Nome do sistema. No Linux vem do os-release (ex.: "Arch Linux").
fn os_name() -> &'static str {
    static NAME: OnceLock<String> = OnceLock::new();
    NAME.get_or_init(|| {
        let release = fs::read_to_string("/etc/os-release")
            .or_else(|_| fs::read_to_string("/usr/lib/os-release"))
            .unwrap_or_default();
        release
            .lines()
            .find_map(|l| l.strip_prefix("NAME="))
            .map(|v| v.trim().trim_matches(|c| c == '"' || c == '\'').to_string())
            .filter(|v| !v.is_empty())
            .unwrap_or_else(|| capitalize(env::consts::OS))
    })
}

/// Arquitetura para a qual o programa foi compilado (ex.: "X86_64").
fn cpu_type() -> String {
    capitalize(env::consts::ARCH)
}

fn capitalize(s: &str) -> String {
    let mut c = s.chars();
    c.next()
        .map(|f| f.to_uppercase().chain(c).collect())
        .unwrap_or_default()
}

/// Troca {OS}, {PType} e {$cava=N}. Vale para as barras e para a lista.
pub(super) fn expand_system(template: &str) -> String {
    let mut text = template
        .replace("{OS}", os_name())
        .replace("{PType}", &cpu_type());
    let mut from = 0;
    while let Some(pos) = text[from..].find("{$cava=") {
        let open = from + pos;
        let Some(len) = text[open..].find('}') else {
            break;
        };
        let close = open + len;
        match text[open + 7..close].trim().parse::<usize>() {
            Ok(n) if (1..=CAVA_MAX_BARS).contains(&n) => {
                let bars = cava_bars(n);
                text.replace_range(open..=close, &bars);
                from = open + bars.len();
            }
            // número inválido: mantém o texto como escrito
            _ => from = close + 1,
        }
    }
    text
}

/// `true` se a tela tem `{$cava=N}` e precisa ser redesenhada sem esperar tecla.
pub fn uses_cava(cfg: &Config) -> bool {
    ["TopBar", "BottomBar"]
        .iter()
        .flat_map(|s| ["Left", "Center", "Right"].map(|k| cfg.getconfig(s, k)))
        .chain([
            cfg.getconfig("File", "format"),
            cfg.getconfig("Disk", "format"),
        ])
        .flatten()
        .any(|t| t.contains("{$cava="))
}
