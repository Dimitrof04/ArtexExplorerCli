//! Linha de digitação dos prompts: cursor, ghost text (InlineMode),
//! menu do TAB (SuggestionsMenu) e histórico salvo na pasta Cache.

use std::{
    env, fs,
    path::{Path, PathBuf},
};

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use crate::{
    command::{COMANDOS_USUARIO, Comando},
    config::Config,
};

const MAX_HISTORY: usize = 500;

/// O que está sendo digitado (decide de onde vêm as sugestões).
#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Plain, // novo arquivo / renomear: sem sugestões
    Dir,   // ir para uma pasta
    Shell, // rodar comando
    Artex, // comandos "/"
}

#[derive(Clone)]
pub struct Suggestion {
    /// O que aparece no menu.
    pub label: String,
    /// Como a linha inteira fica ao aceitar.
    line: String,
}

pub struct Popup {
    pub items: Vec<Suggestion>,
    pub sel: usize,
}

pub enum LineEvent {
    Stay,
    Cancel,
    Submit(String),
}

pub struct LineInput {
    chars: Vec<char>,
    /// Posição do cursor em caracteres (não em bytes, por causa dos acentos).
    pub cursor: usize,
    /// Sugestão completa da linha (estilo fish).
    ghost: Option<String>,
    pub popup: Option<Popup>,
    kind: Kind,
    cwd: PathBuf,
    inline: bool,
    menu: bool,
    /// `[General] Cache`: 0 = não lê nem grava nada na pasta Cache.
    cache: bool,
    history: Vec<String>,
    programs: Option<Vec<String>>,
}

fn flag(cfg: &Config, key: &str) -> bool {
    matches!(
        cfg.get_or("General", key, "1").trim().to_ascii_lowercase().as_str(),
        "1" | "true"
    )
}

impl LineInput {
    pub fn new(text: &str, action: &Comando, cwd: &Path, cfg: &Config) -> Self {
        let kind = match action {
            Comando::GotoDir(_) => Kind::Dir,
            Comando::RunCommand(_) => Kind::Shell,
            Comando::ExecuteCommand(_) => Kind::Artex,
            _ => Kind::Plain,
        };
        let chars: Vec<char> = text.chars().collect();
        let cache = flag(cfg, "Cache");
        Self {
            cursor: chars.len(),
            chars,
            ghost: None,
            popup: None,
            kind,
            cwd: cwd.to_path_buf(),
            inline: flag(cfg, "InlineMode"),
            menu: flag(cfg, "SuggestionsMenu"),
            cache,
            history: if cache { load_history(kind) } else { Vec::new() },
            programs: None,
        }
    }

    pub fn text(&self) -> String {
        self.chars.iter().collect()
    }

    /// Parte cinza que aparece depois do texto. Só com o cursor no fim.
    pub fn ghost_tail(&self) -> String {
        match &self.ghost {
            Some(g) if self.cursor == self.chars.len() && self.popup.is_none() => {
                g.chars().skip(self.chars.len()).collect()
            }
            _ => String::new(),
        }
    }

    pub fn handle_key(&mut self, k: KeyEvent) -> LineEvent {
        // com o menu aberto, ele tem prioridade
        if let Some(p) = &mut self.popup {
            let n = p.items.len();
            match k.code {
                KeyCode::Tab | KeyCode::Down => {
                    p.sel = (p.sel + 1) % n;
                    return LineEvent::Stay;
                }
                KeyCode::BackTab | KeyCode::Up => {
                    p.sel = (p.sel + n - 1) % n;
                    return LineEvent::Stay;
                }
                KeyCode::Enter => {
                    let line = p.items[p.sel].line.clone();
                    self.replace(&line);
                    return LineEvent::Stay;
                }
                KeyCode::Esc => {
                    self.popup = None;
                    self.update_ghost();
                    return LineEvent::Stay;
                }
                _ => self.popup = None, // outra tecla fecha o menu e segue normal
            }
        }

        // AltGr no Windows chega como Ctrl+Alt, então só o Ctrl sozinho é ignorado
        let ctrl = k.modifiers.contains(KeyModifiers::CONTROL)
            && !k.modifiers.contains(KeyModifiers::ALT);
        let at_end = self.cursor == self.chars.len();

        match k.code {
            KeyCode::Esc => return LineEvent::Cancel,
            KeyCode::Enter => {
                let text = self.text();
                self.save_history(&text);
                return LineEvent::Submit(text);
            }
            KeyCode::Left => {
                self.cursor = self.cursor.saturating_sub(1);
            }
            KeyCode::Right | KeyCode::End if at_end => {
                if let Some(g) = self.ghost.clone() {
                    self.replace(&g);
                }
            }
            KeyCode::Right => self.cursor += 1,
            KeyCode::Home => self.cursor = 0,
            KeyCode::End => self.cursor = self.chars.len(),
            KeyCode::Backspace if self.cursor > 0 => {
                self.cursor -= 1;
                self.chars.remove(self.cursor);
                self.update_ghost();
            }
            KeyCode::Delete if !at_end => {
                self.chars.remove(self.cursor);
                self.update_ghost();
            }
            KeyCode::Char(c) if !ctrl => {
                self.chars.insert(self.cursor, c);
                self.cursor += 1;
                self.update_ghost();
            }
            KeyCode::Tab if self.menu => self.open_popup(),
            _ => {}
        }
        LineEvent::Stay
    }

    fn replace(&mut self, line: &str) {
        self.chars = line.chars().collect();
        self.cursor = self.chars.len();
        self.popup = None;
        self.update_ghost();
    }

    /// TAB: completa o que está antes do cursor (o resto da linha é mantido).
    fn open_popup(&mut self) {
        let head: String = self.chars[..self.cursor].iter().collect();
        let tail: String = self.chars[self.cursor..].iter().collect();
        let mut items = self.complete(&head);
        if items.len() == 1 {
            let line = items.remove(0).line;
            self.replace(&format!("{line}{tail}"));
            self.cursor -= tail.chars().count();
        } else if !items.is_empty() {
            for it in &mut items {
                it.line.push_str(&tail);
            }
            self.popup = Some(Popup { items, sel: 0 });
        }
    }

    /// Ghost text: primeiro o histórico (mais recente), depois o autocompletar.
    fn update_ghost(&mut self) {
        self.ghost = None;
        let text = self.text();
        if !self.inline || self.kind == Kind::Plain || text.is_empty() {
            return;
        }
        let longer = |line: &str| line.chars().count() > self.chars.len();
        let from_history = self
            .history
            .iter()
            .rev()
            .find(|h| h.starts_with(&text) && longer(h.as_str()))
            .cloned();
        self.ghost = from_history.or_else(|| {
            if text.ends_with(' ') {
                return None;
            }
            self.complete(&text)
                .into_iter()
                .map(|s| s.line)
                .find(|l| l.starts_with(&text) && l.chars().count() > self.chars.len())
        });
    }

    // ------------------------------------------------------- sugestões

    fn complete(&mut self, head: &str) -> Vec<Suggestion> {
        match self.kind {
            Kind::Plain => Vec::new(),
            Kind::Dir => paths(&self.cwd, "", head, true, false),
            Kind::Shell => self.shell(head),
            Kind::Artex => {
                let slash = if head.starts_with('/') { "/" } else { "" };
                let rest = &head[slash.len()..];
                match rest.split_once(' ') {
                    None => {
                        let typed = rest.to_lowercase();
                        COMANDOS_USUARIO
                            .iter()
                            .filter(|(n, _)| n.starts_with(&typed))
                            .map(|(n, _)| Suggestion {
                                label: (*n).to_string(),
                                line: format!("{slash}{n}"),
                            })
                            .collect()
                    }
                    Some((name, arg)) if name.eq_ignore_ascii_case("gotodir") => {
                        paths(&self.cwd, &format!("{slash}{name} "), arg, true, false)
                    }
                    Some((name, arg)) if name.eq_ignore_ascii_case("runcommand") => {
                        let before = format!("{slash}{name} ");
                        self.shell(arg)
                            .into_iter()
                            .map(|s| Suggestion {
                                line: format!("{before}{}", s.line),
                                label: s.label,
                            })
                            .collect()
                    }
                    Some(_) => Vec::new(),
                }
            }
        }
    }

    /// 1ª palavra = programas do PATH; o resto = arquivos e pastas.
    fn shell(&mut self, head: &str) -> Vec<Suggestion> {
        // acha o começo da última palavra, respeitando aspas
        let mut start = 0;
        let mut quoted = false;
        for (i, c) in head.char_indices() {
            match c {
                '"' => quoted = !quoted,
                ' ' if !quoted => start = i + 1,
                _ => {}
            }
        }
        let (before, word) = head.split_at(start);
        let is_path = word.contains(is_sep) || word.starts_with(['.', '~', '"']);
        if before.trim().is_empty() && !is_path {
            if word.is_empty() {
                return Vec::new();
            }
            let typed = fold(word);
            return self
                .programs
                .get_or_insert_with(list_programs)
                .iter()
                .filter(|p| fold(p).starts_with(&typed))
                .map(|p| Suggestion {
                    label: p.clone(),
                    line: format!("{before}{p}"),
                })
                .collect();
        }
        paths(&self.cwd, before, &word.replace('"', ""), false, true)
    }

    // ------------------------------------------------------- histórico

    fn save_history(&mut self, text: &str) {
        // começou com espaço = não salva (igual ao fish)
        if !self.cache || text.trim().is_empty() || text.starts_with(' ') {
            return;
        }
        let Some(file) = history_file(self.kind) else {
            return;
        };
        self.history.retain(|h| h != text);
        self.history.push(text.to_string());
        let skip = self.history.len().saturating_sub(MAX_HISTORY);
        if let Some(dir) = file.parent() {
            let _ = fs::create_dir_all(dir);
        }
        let _ = fs::write(file, self.history[skip..].join("\n") + "\n");
    }
}

fn is_sep(c: char) -> bool {
    c == '/' || (cfg!(windows) && c == '\\')
}

/// No Windows, maiúscula/minúscula não faz diferença.
fn fold(s: &str) -> String {
    if cfg!(windows) {
        s.to_lowercase()
    } else {
        s.to_string()
    }
}

fn home() -> Option<PathBuf> {
    env::var_os("HOME")
        .or_else(|| env::var_os("USERPROFILE"))
        .map(PathBuf::from)
}

/// Completa o caminho `typed`; `before` é o trecho da linha que fica antes dele.
fn paths(cwd: &Path, before: &str, typed: &str, only_dirs: bool, quote: bool) -> Vec<Suggestion> {
    let cut = typed.rfind(is_sep).map_or(0, |i| i + 1);
    let (dir, partial) = typed.split_at(cut);
    let expanded = match dir.strip_prefix('~') {
        Some(rest) => home().map(|h| h.join(rest.trim_start_matches(is_sep))),
        None => Some(cwd.join(dir)),
    };
    let Some(Ok(entries)) = expanded.map(fs::read_dir) else {
        return Vec::new();
    };
    let sep = dir
        .chars()
        .rev()
        .find(|c| is_sep(*c))
        .unwrap_or(std::path::MAIN_SEPARATOR);
    let wanted = fold(partial);
    let mut found: Vec<(bool, String)> = entries
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            let is_dir = e.path().is_dir();
            // ocultos só aparecem se a pessoa digitar o ponto
            let hidden = name.starts_with('.') && !partial.starts_with('.');
            (!hidden && (is_dir || !only_dirs) && fold(&name).starts_with(&wanted))
                .then_some((is_dir, name))
        })
        .collect();
    // pastas primeiro, depois em ordem alfabética
    found.sort_by_key(|(is_dir, name)| (!*is_dir, name.to_lowercase()));
    found
        .into_iter()
        .map(|(is_dir, mut name)| {
            if is_dir {
                name.push(sep);
            }
            let mut path = format!("{dir}{name}");
            if quote && path.contains(' ') {
                path = format!("\"{path}\"");
            }
            Suggestion {
                label: name,
                line: format!("{before}{path}"),
            }
        })
        .collect()
}

fn list_programs() -> Vec<String> {
    let Some(path) = env::var_os("PATH") else {
        return Vec::new();
    };
    let mut list: Vec<String> = env::split_paths(&path)
        .filter_map(|d| fs::read_dir(d).ok())
        .flat_map(|rd| rd.flatten())
        .filter_map(|e| {
            let p = e.path();
            if cfg!(windows) {
                let ext = p.extension()?.to_str()?.to_ascii_lowercase();
                if !matches!(ext.as_str(), "exe" | "bat" | "cmd") {
                    return None;
                }
                p.file_stem()?.to_str().map(str::to_string)
            } else {
                p.is_file().then(|| e.file_name().to_string_lossy().into_owned())
            }
        })
        .collect();
    list.sort();
    list.dedup();
    list
}

// ----------------------------------------------------------- pasta Cache

fn cache_dir() -> Option<PathBuf> {
    let base = if cfg!(windows) {
        PathBuf::from(env::var_os("LOCALAPPDATA")?)
    } else if cfg!(target_os = "macos") {
        home()?.join("Library/Application Support")
    } else {
        env::var_os("XDG_CONFIG_HOME")
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
            .or_else(|| home().map(|h| h.join(".config")))?
    };
    Some(base.join("ArtexExplorer").join("Cache"))
}

fn history_file(kind: Kind) -> Option<PathBuf> {
    let name = match kind {
        Kind::Plain => return None,
        Kind::Dir => "history_goto.txt",
        Kind::Shell => "history_run.txt",
        Kind::Artex => "history_artex.txt",
    };
    Some(cache_dir()?.join(name))
}

fn load_history(kind: Kind) -> Vec<String> {
    history_file(kind)
        .and_then(|f| fs::read_to_string(f).ok())
        .map(|s| s.lines().map(str::to_string).collect())
        .unwrap_or_default()
}
