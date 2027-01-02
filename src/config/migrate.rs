//! Primeira execução depois da troca: leva o Config.ini antigo para o Lua.

use super::themes::assignments;

pub(super) fn from_ini(default_content: &str, ini: &str) -> String {
    let lines = assignments(ini.lines());
    format!(
        "{}\n\n-- Valores migrados do seu Config.ini\n{}\n",
        default_content.trim_end(),
        lines.join("\n")
    )
}
