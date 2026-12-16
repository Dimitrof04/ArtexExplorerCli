//! Editor/visualizador de texto nativo (ReadOnly ou Write+Read).
//! Independente do resto: só recebe teclas e desenha na tela.

use std::{
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
};

use crossterm::{
    cursor::{Hide, MoveTo, Show},
    event::{KeyCode, KeyEvent, KeyModifiers},
    queue,
    style::{Attribute, Print, SetAttribute},
    terminal::{Clear, ClearType},
};

use crate::util::fit;

const MAX_BYTES: u64 = 10 * 1024 * 1024;

pub enum EditorEvent {
    Stay,
    Close(String),
}

pub struct Editor {
    path: PathBuf,
    name: String,
    lines: Vec<String>,
    crlf: bool,
    readonly: bool,
    dirty: bool,
    cy: usize,
    cx: usize, // índice de caractere (não de byte)
    top: usize,
    left: usize,
    view_h: usize,
    ask_save: bool,
    msg: String,
}

fn byte_idx(s: &str, ci: usize) -> usize {
    s.char_indices().nth(ci).map(|(b, _)| b).unwrap_or(s.len())
}

impl Editor {
    pub fn open(path: &Path, readonly: bool) -> Result<Editor, String> {
        let meta = fs::metadata(path).map_err(|e| e.to_string())?;
        if meta.len() > MAX_BYTES {
            return Err("arquivo grande demais para o editor (máx. 10 MB)".into());
        }
        let bytes = fs::read(path).map_err(|e| e.to_string())?;
        let text =
            String::from_utf8(bytes).map_err(|_| "não é texto UTF-8 (arquivo binário?)".to_string())?;
        let crlf = text.contains("\r\n");
        let lines: Vec<String> = text
            .split('\n')
            .map(|l| {
                if crlf {
                    l.strip_suffix('\r').unwrap_or(l).to_string()
                } else {
                    l.to_string()
                }
            })
            .collect();
        Ok(Editor {
            path: path.to_path_buf(),
            name: path
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_default(),
            lines,
            crlf,
            readonly,
            dirty: false,
            cy: 0,
            cx: 0,
            top: 0,
            left: 0,
            view_h: 20,
            ask_save: false,
            msg: String::new(),
        })
    }

    fn save(&mut self) -> io::Result<()> {
        let eol = if self.crlf { "\r\n" } else { "\n" };
        fs::write(&self.path, self.lines.join(eol))?;
        self.dirty = false;
        Ok(())
    }

    fn line_len(&self, y: usize) -> usize {
        self.lines[y].chars().count()
    }

    fn clamp_cx(&mut self) {
        self.cx = self.cx.min(self.line_len(self.cy));
    }

    fn request_close(&mut self) -> EditorEvent {
        if self.dirty {
            self.ask_save = true;
            EditorEvent::Stay
        } else {
            EditorEvent::Close(String::new())
        }
    }

    pub fn handle_key(&mut self, k: KeyEvent) -> EditorEvent {
        let ctrl = k.modifiers.contains(KeyModifiers::CONTROL);

        if self.ask_save {
            return match k.code {
                KeyCode::Char('y' | 'Y' | 's' | 'S') => match self.save() {
                    Ok(_) => EditorEvent::Close(format!("Salvo: {}", self.name)),
                    Err(e) => {
                        self.ask_save = false;
                        self.msg = format!("Erro ao salvar: {}", e);
                        EditorEvent::Stay
                    }
                },
                KeyCode::Char('n' | 'N') => EditorEvent::Close("Alterações descartadas".into()),
                _ => {
                    self.ask_save = false;
                    EditorEvent::Stay
                }
            };
        }

        self.msg.clear();
        match k.code {
            KeyCode::Esc => return self.request_close(),
            KeyCode::Char('c' | 'C') if ctrl => return self.request_close(),
            KeyCode::Char('q' | 'Q') if self.readonly && !ctrl => return self.request_close(),
            KeyCode::Char('s' | 'S') if ctrl && !self.readonly => {
                self.msg = match self.save() {
                    Ok(_) => "Salvo".into(),
                    Err(e) => format!("Erro ao salvar: {}", e),
                };
                return EditorEvent::Stay;
            }
            _ => {}
        }

        if self.readonly {
            self.key_readonly(k);
        } else {
            self.key_edit(k, ctrl);
        }
        EditorEvent::Stay
    }

    fn key_readonly(&mut self, k: KeyEvent) {
        let last = self.lines.len() - 1;
        let page = self.view_h.max(1);
        match k.code {
            KeyCode::Up | KeyCode::Char('w' | 'W') => self.cy = self.cy.saturating_sub(1),
            KeyCode::Down | KeyCode::Char('s' | 'S') => self.cy = (self.cy + 1).min(last),
            KeyCode::PageUp => self.cy = self.cy.saturating_sub(page),
            KeyCode::PageDown => self.cy = (self.cy + page).min(last),
            KeyCode::Home => self.cy = 0,
            KeyCode::End => self.cy = last,
            KeyCode::Left => self.cx = self.cx.saturating_sub(4),
            KeyCode::Right => self.cx += 4,
            _ => {}
        }
        self.clamp_cx();
    }

    fn key_edit(&mut self, k: KeyEvent, ctrl: bool) {
        match k.code {
            KeyCode::Up => {
                if self.cy > 0 {
                    self.cy -= 1;
                }
            }
            KeyCode::Down => {
                if self.cy + 1 < self.lines.len() {
                    self.cy += 1;
                }
            }
            KeyCode::Left => {
                if self.cx > 0 {
                    self.cx -= 1;
                } else if self.cy > 0 {
                    self.cy -= 1;
                    self.cx = self.line_len(self.cy);
                }
            }
            KeyCode::Right => {
                if self.cx < self.line_len(self.cy) {
                    self.cx += 1;
                } else if self.cy + 1 < self.lines.len() {
                    self.cy += 1;
                    self.cx = 0;
                }
            }
            KeyCode::Home => self.cx = 0,
            KeyCode::End => self.cx = self.line_len(self.cy),
            KeyCode::PageUp => self.cy = self.cy.saturating_sub(self.view_h.max(1)),
            KeyCode::PageDown => {
                self.cy = (self.cy + self.view_h.max(1)).min(self.lines.len() - 1)
            }
            KeyCode::Enter => {
                let b = byte_idx(&self.lines[self.cy], self.cx);
                let tail = self.lines[self.cy].split_off(b);
                self.lines.insert(self.cy + 1, tail);
                self.cy += 1;
                self.cx = 0;
                self.dirty = true;
            }
            KeyCode::Backspace => {
                if self.cx > 0 {
                    let b = byte_idx(&self.lines[self.cy], self.cx - 1);
                    self.lines[self.cy].remove(b);
                    self.cx -= 1;
                    self.dirty = true;
                } else if self.cy > 0 {
                    let cur = self.lines.remove(self.cy);
                    self.cy -= 1;
                    self.cx = self.line_len(self.cy);
                    self.lines[self.cy].push_str(&cur);
                    self.dirty = true;
                }
            }
            KeyCode::Delete => {
                if self.cx < self.line_len(self.cy) {
                    let b = byte_idx(&self.lines[self.cy], self.cx);
                    self.lines[self.cy].remove(b);
                    self.dirty = true;
                } else if self.cy + 1 < self.lines.len() {
                    let next = self.lines.remove(self.cy + 1);
                    self.lines[self.cy].push_str(&next);
                    self.dirty = true;
                }
            }
            KeyCode::Tab => {
                let b = byte_idx(&self.lines[self.cy], self.cx);
                self.lines[self.cy].insert_str(b, "    ");
                self.cx += 4;
                self.dirty = true;
            }
            KeyCode::Char(c) if !ctrl => {
                let b = byte_idx(&self.lines[self.cy], self.cx);
                self.lines[self.cy].insert(b, c);
                self.cx += 1;
                self.dirty = true;
            }
            _ => {}
        }
        self.clamp_cx();
    }

    pub fn draw(&mut self, out: &mut impl Write, w: usize, h: usize) -> io::Result<()> {
        let body_h = h.saturating_sub(2).max(1);
        self.view_h = body_h;
        if self.cy < self.top {
            self.top = self.cy;
        }
        if self.cy >= self.top + body_h {
            self.top = self.cy + 1 - body_h;
        }
        let gutter = self.lines.len().to_string().len() + 1;
        let text_w = w.saturating_sub(gutter + 1).max(1);
        if self.cx < self.left {
            self.left = self.cx;
        }
        if self.cx >= self.left + text_w {
            self.left = self.cx + 1 - text_w;
        }

        let mode = if self.readonly { "ReadOnly" } else { "Write+Read" };
        let head = format!(
            " {} [{}]{} ",
            self.name,
            mode,
            if self.dirty { " *modificado" } else { "" }
        );
        queue!(
            out,
            MoveTo(0, 0),
            Clear(ClearType::CurrentLine),
            SetAttribute(Attribute::Reverse),
            Print(fit(&head, w)),
            SetAttribute(Attribute::Reset)
        )?;

        for row in 0..body_h {
            let idx = self.top + row;
            queue!(out, MoveTo(0, (row + 1) as u16), Clear(ClearType::CurrentLine))?;
            if let Some(l) = self.lines.get(idx) {
                let vis: String = l
                    .chars()
                    .skip(self.left)
                    .take(text_w)
                    .map(|c| if c.is_control() { ' ' } else { c })
                    .collect();
                queue!(out, Print(format!("{:>g$} {}", idx + 1, vis, g = gutter - 1)))?;
            }
        }

        let foot = if self.ask_save {
            "Salvar alterações? y = salvar e fechar | n = descartar | outra tecla = continuar".to_string()
        } else if !self.msg.is_empty() {
            self.msg.clone()
        } else if self.readonly {
            format!(
                "W/S/setas rolam | PgUp/PgDn | Home/End topo/fim | Esc ou Q fecha   linha {}/{}",
                self.cy + 1,
                self.lines.len()
            )
        } else {
            format!(
                "Ctrl+S salva | Esc/Ctrl+C fecha   linha {}/{} col {}",
                self.cy + 1,
                self.lines.len(),
                self.cx + 1
            )
        };
        queue!(
            out,
            MoveTo(0, (h.saturating_sub(1)) as u16),
            Clear(ClearType::CurrentLine),
            SetAttribute(Attribute::Reverse),
            Print(fit(&foot, w)),
            SetAttribute(Attribute::Reset)
        )?;

        if self.readonly || self.ask_save {
            queue!(out, Hide)?;
        } else {
            queue!(
                out,
                MoveTo((gutter + self.cx - self.left) as u16, (1 + self.cy - self.top) as u16),
                Show
            )?;
        }
        Ok(())
    }
}
