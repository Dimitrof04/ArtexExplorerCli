//! Desenho da tela.

use std::io::{self, Write};

use crossterm::{
    cursor::{Hide, MoveTo},
    queue,
    style::{Attribute, Print, SetAttribute},
    terminal::{self, Clear, ClearType},
};

use crate::{
    app::{App, Entry, Mode},
    menu::Menu,
    util::{fit, fmt_size, short_path, trunc_start},
};

fn display_name(e: &Entry) -> String {
    if e.is_parent || !e.name.contains(char::is_whitespace) {
        e.name.clone()
    } else {
        format!("\"{}\"", e.name)
    }
}

fn boxed(text: &str, text_w: usize) -> String {
    format!("| {} |", fit(text, text_w))
}

fn menu_rows(m: &Menu, inner: usize) -> Vec<(String, bool)> {
    let tw = inner.saturating_sub(2);
    let mut v = vec![(boxed(&m.title, tw), false), (boxed("", tw), false)];
    for (i, it) in m.items.iter().enumerate() {
        let sel = i == m.sel;
        let line = format!("{} {}. {}", if sel { '*' } else { ' ' }, i + 1, it.label);
        v.push((boxed(&line, tw), sel));
    }
    v.push((boxed("", tw), false));
    v.push((
        boxed("W/S ou setas movem | Enter/O escolhe | 1-9 atalho | Esc cancela", tw),
        false,
    ));
    v
}

fn list_rows(app: &App, visible: usize, w: usize, inner: usize) -> Vec<(String, bool)> {
    let name_w = w.saturating_sub(47).max(8);
    let mut v = Vec::new();
    for row in 0..visible {
        let idx = app.scroll + row;
        let Some(e) = app.entries.get(idx) else { break };
        let cur = if idx == app.selected { '*' } else { ' ' };
        let mark = match (app.copy_list.contains(&e.path), app.move_list.contains(&e.path)) {
            (true, true) => 'b',
            (true, false) => 'c',
            (false, true) => 'x',
            _ => ' ',
        };
        let size = match (e.is_dir, e.size) {
            (_, Some(s)) => fmt_size(s),
            (true, None) => "...".into(),
            _ => String::new(),
        };
        let items = match (e.is_dir, e.items) {
            (true, Some(n)) => format!("{}itens", n),
            (true, None) => "-".into(),
            _ => String::new(),
        };
        let line = format!(
            "| {}{} {} {} {} {} {} |",
            cur,
            mark,
            fit(&display_name(e), name_w),
            fit(if e.is_dir { "Folder" } else { "File" }, 8),
            fit(if e.hidden { "Hidden" } else { "Visible" }, 8),
            fit(&size, 10),
            fit(&items, 10),
        );
        let _ = inner;
        v.push((line, idx == app.selected));
    }
    v
}

pub fn draw(app: &mut App, out: &mut impl Write) -> io::Result<()> {
    let (tw, th) = terminal::size()?;
    let (w, h) = (tw as usize, th as usize);

    if let Mode::Editor(ed) = &mut app.mode {
        return ed.draw(out, w, h);
    }
    queue!(out, Hide)?;

    let visible = h.saturating_sub(6).max(1);
    let inner = w.saturating_sub(2);

    if app.selected < app.scroll {
        app.scroll = app.selected;
    }
    if app.selected >= app.scroll + visible {
        app.scroll = app.selected + 1 - visible;
    }

    // ---- borda superior: caminho ........ posição/total
    let path_s = if app.short_path {
        short_path(&app.cwd)
    } else {
        app.cwd.display().to_string()
    };
    let (pos, total) = app.position();
    let right = format!(" {}/{} ", pos, total);
    let rl = right.chars().count();
    let left = trunc_start(&format!(" {} ", path_s), inner.saturating_sub(rl + 1));
    let dashes = inner.saturating_sub(left.chars().count() + rl);
    queue!(
        out,
        MoveTo(0, 0),
        Clear(ClearType::CurrentLine),
        Print(format!("+{}{}{}+", left, "-".repeat(dashes), right))
    )?;

    // ---- corpo
    let mut rows = match &app.mode {
        Mode::Menu(m) => menu_rows(m, inner),
        _ => list_rows(app, visible, w, inner),
    };
    rows.truncate(visible);
    let blank = format!("|{}|", " ".repeat(inner));
    for row in 0..visible {
        queue!(out, MoveTo(0, (row + 1) as u16), Clear(ClearType::CurrentLine))?;
        match rows.get(row) {
            Some((line, true)) => queue!(
                out,
                SetAttribute(Attribute::Reverse),
                Print(line),
                SetAttribute(Attribute::Reset)
            )?,
            Some((line, false)) => queue!(out, Print(line))?,
            None => queue!(out, Print(&blank))?,
        }
    }

    // ---- borda inferior
    let yb = (visible + 1) as u16;
    queue!(
        out,
        MoveTo(0, yb),
        Clear(ClearType::CurrentLine),
        Print(format!("+{}+", "-".repeat(inner)))
    )?;

    // ---- ajuda
    let help = [
        "H show/hide  W/Up Sobe  S/Down Desce  O/Enter open  R Rename  N New  P short path G go to folder",
        "D delete  C copy  X cut  V Paste  Z zip/unzip  Ctrl+C close Shift+G open partition menu",
        "Shift+C add to copylist   Shift+X add to movelist",
    ];
    
    for (i, l) in help.iter().enumerate() {
        queue!(
            out,
            MoveTo(0, yb + 1 + i as u16),
            Clear(ClearType::CurrentLine),
            Print(l.chars().take(w).collect::<String>())
        )?;
    }

    // ---- status / prompt
    let status = match &app.mode {
        Mode::Input { prompt, buf, .. } => format!("{}{}_", prompt, buf),
        Mode::Confirm { text, .. } => format!("{} (y/n)", text),
        _ => format!(
            "[copylist:{} movelist:{}] {}",
            app.copy_list.len(),
            app.move_list.len(),
            app.status
        ),
    };
    queue!(
        out,
        MoveTo(0, yb + 4),
        Clear(ClearType::CurrentLine),
        Print(status.chars().take(w).collect::<String>())
    )?;
    Ok(())
}
