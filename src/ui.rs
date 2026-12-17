//! Desenho da tela.

use std::env;
use std::io::{self, Write};

use crossterm::{
    cursor::{Hide, MoveTo},
    queue,
    style::{Attribute, Color, Print, ResetColor, SetAttribute, SetBackgroundColor, SetForegroundColor},
    terminal::{self, Clear, ClearType},
};

use crate::{
    app::{App, Entry, Mode},
    config::Config,
    menu::Menu,
    util::{fit, fmt_size_with_precision, format_path_mode, parse_hex_color, short_path, system_date_time, trunc_start},
};

struct UiTheme {
    corner: char,
    selected_char: char,
    show_keys: bool,
    max_float: usize,
    mode: String,
    normal_bg: Option<Color>,
    normal_fg: Option<Color>,
    selected_bg: Option<Color>,
    selected_fg: Option<Color>,
}

impl UiTheme {
    fn from_config(cfg: &Config) -> Self {
        Self {
            corner: cfg
                .getconfig("General", "Corner")
                .and_then(|s| s.chars().next())
                .unwrap_or('+'),
            selected_char: cfg
                .getconfig("General", "selected")
                .and_then(|s| s.chars().next())
                .unwrap_or('*'),
            show_keys: cfg.get_as::<u8>("General", "ShowKeys").unwrap_or(1) != 0,
            max_float: cfg.get_as::<usize>("General", "Maxfloat").unwrap_or(2),
            mode: cfg.get_or("General", "Mode", "sys").to_string(),
            normal_bg: parse_color(cfg.getconfig("Normal", "Background")),
            normal_fg: parse_color(cfg.getconfig("Normal", "TextColor")),
            selected_bg: parse_color(cfg.getconfig("Selected", "Background")),
            selected_fg: parse_color(cfg.getconfig("Selected", "TextColor")),
        }
    }
}

fn parse_color(raw: Option<&str>) -> Option<Color> {
    let (r, g, b) = parse_hex_color(raw?)?;
    Some(Color::Rgb { r, g, b })
}

struct BarContext {
    selected: String,
    total: String,
    Dname: String,
    size: String,
    date: String,
    time: String,
    entry_type: String,
    path: String,
    username: String,
    version: String,
}

impl BarContext {
    fn from_app(app: &App, theme: &UiTheme) -> Self {
        let (pos, total) = app.position();
        let raw_path = if app.short_path {
            short_path(&app.cwd)
        } else {
            app.cwd.display().to_string()
        };
        let path = format_path_mode(&raw_path, &theme.mode);
        let Dname = app
            .cwd
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| path.clone());

        let selected = app.entries.get(app.selected);
        let size = match selected {
            Some(e) => match (e.is_dir, e.size) {
                (_, Some(s)) => fmt_size_with_precision(s, theme.max_float),
                (true, None) => "...".into(),
                _ => String::new(),
            },
            None => String::new(),
        };
        let entry_type = match selected {
            Some(e) if e.is_parent => "Parent".into(),
            Some(e) if e.is_dir => "Folder".into(),
            Some(_) => "File".into(),
            None => String::new(),
        };
        let (date, time) = system_date_time();
        let username = env::var("USERNAME")
            .or_else(|_| env::var("USER"))
            .unwrap_or_default();

        Self {
            selected: pos.to_string(),
            total: total.to_string(),
            Dname,
            size,
            date,
            time,
            entry_type,
            path,
            username,
            version: env!("CARGO_PKG_VERSION").to_string(),
        }
    }

    fn expand(&self, template: &str) -> String {
        template
            .replace("{selected}", &self.selected)
            .replace("{total}", &self.total)
            .replace("{Dname}", &self.Dname)
            .replace("{size}", &self.size)
            .replace("{date}", &self.date)
            .replace("{time}", &self.time)
            .replace("{type}", &self.entry_type)
            .replace("{path}", &self.path)
            .replace("{username}", &self.username)
            .replace("{Version}", &self.version)
    }
}

fn pad_slot(raw: Option<&str>, ctx: &BarContext) -> Option<String> {
    let tpl = raw?;
    let expanded = ctx.expand(tpl);
    if expanded.trim().is_empty() {
        None
    } else {
        Some(format!(" {} ", expanded))
    }
}

fn write_chars(buf: &mut [char], start: usize, text: &str) -> usize {
    let mut written = 0;
    for (offset, ch) in text.chars().enumerate() {
        let idx = start + offset;
        if idx >= buf.len() {
            break;
        }
        buf[idx] = ch;
        written += 1;
    }
    start + written
}

fn render_bar(
    cfg: &Config,
    section: &str,
    ctx: &BarContext,
    inner: usize,
    corner: char,
    default_left: Option<&str>,
    default_right: Option<&str>,
) -> String {
    let left_raw = cfg.getconfig(section, "Left").or(default_left);
    let center_raw = cfg.getconfig(section, "Center");
    let right_raw = cfg.getconfig(section, "Right").or(default_right);

    let left = pad_slot(left_raw, ctx);
    let center = pad_slot(center_raw, ctx);
    let right = pad_slot(right_raw, ctx);

    let mut buf = vec!['-'; inner];

    let center_span = if let Some(ref c) = center {
        let cl = c.chars().count();
        if cl >= inner {
            let trimmed = trunc_start(c, inner);
            write_chars(&mut buf, 0, &trimmed);
            Some((0, inner))
        } else {
            let start = (inner - cl) / 2;
            let end = write_chars(&mut buf, start, c);
            Some((start, end))
        }
    } else {
        None
    };

    let right_len = right.as_ref().map_or(0, |r| r.chars().count());
    let left_end = if let Some(ref l) = left {
        let max_left = match center_span {
            Some((c_start, _)) => c_start.saturating_sub(1),
            None if right_len > 0 => inner.saturating_sub(right_len + 1),
            None => inner,
        };
        if max_left > 0 {
            let fitted = trunc_start(l, max_left);
            write_chars(&mut buf, 0, &fitted)
        } else {
            0
        }
    } else {
        0
    };

    if let Some(ref r) = right {
        let min_right_start = center_span.map_or(left_end, |(_, c_end)| c_end.max(left_end));
        let available = inner.saturating_sub(min_right_start);
        if available > 0 {
            let fitted = if right_len > available {
                trunc_start(r, available)
            } else {
                r.clone()
            };
            let fl = fitted.chars().count();
            let r_start = inner.saturating_sub(fl);
            write_chars(&mut buf, r_start, &fitted);
        }
    }

    let middle: String = buf.into_iter().collect();
    format!("{}{}{}", corner, middle, corner)
}

fn apply_colors(out: &mut impl Write, bg: Option<Color>, fg: Option<Color>) -> io::Result<()> {
    if let Some(c) = bg {
        queue!(out, SetBackgroundColor(c))?;
    }
    if let Some(c) = fg {
        queue!(out, SetForegroundColor(c))?;
    }
    Ok(())
}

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

fn menu_rows(m: &Menu, inner: usize, selected_char: char) -> Vec<(String, bool)> {
    let tw = inner.saturating_sub(2);
    let mut v = vec![(boxed(&m.title, tw), false), (boxed("", tw), false)];
    for (i, it) in m.items.iter().enumerate() {
        let sel = i == m.sel;
        let line = format!(
            "{} {}. {}",
            if sel { selected_char } else { ' ' },
            i + 1,
            it.label
        );
        v.push((boxed(&line, tw), sel));
    }
    v.push((boxed("", tw), false));
    v.push((
        boxed("W/S ou setas movem | Enter/O escolhe | 1-9 atalho | Esc cancela", tw),
        false,
    ));
    v
}

fn list_rows(app: &App, visible: usize, w: usize, theme: &UiTheme) -> Vec<(String, bool)> {
    let name_w = w.saturating_sub(47).max(8);
    let mut v = Vec::new();
    for row in 0..visible {
        let idx = app.scroll + row;
        let Some(e) = app.entries.get(idx) else { break };
        let cur = if idx == app.selected {
            theme.selected_char
        } else {
            ' '
        };
        let mark = match (app.copy_list.contains(&e.path), app.move_list.contains(&e.path)) {
            (true, true) => 'b',
            (true, false) => 'c',
            (false, true) => 'x',
            _ => ' ',
        };
        let size = match (e.is_dir, e.size) {
            (_, Some(s)) => fmt_size_with_precision(s, theme.max_float),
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

    let theme = UiTheme::from_config(&app.config);
    let help_rows: usize = if theme.show_keys { 3 } else { 0 };
    let visible = h.saturating_sub(3 + help_rows).max(1);
    let inner = w.saturating_sub(2);

    if app.selected < app.scroll {
        app.scroll = app.selected;
    }
    if app.selected >= app.scroll + visible {
        app.scroll = app.selected + 1 - visible;
    }

    let bar_ctx = BarContext::from_app(app, &theme);

    apply_colors(out, theme.normal_bg, theme.normal_fg)?;

    // ---- borda superior
    let top_bar = render_bar(
        &app.config,
        "TopBar",
        &bar_ctx,
        inner,
        theme.corner,
        Some("{path}"),
        Some("{min}/{total}"),
    );
    queue!(
        out,
        MoveTo(0, 0),
        Clear(ClearType::CurrentLine),
        Print(top_bar)
    )?;

    // ---- corpo
    let mut rows = match &app.mode {
        Mode::Menu(m) => menu_rows(m, inner, theme.selected_char),
        _ => list_rows(app, visible, w, &theme),
    };
    rows.truncate(visible);
    let blank = format!("|{}|", " ".repeat(inner));
    let has_custom_selected = theme.selected_bg.is_some() || theme.selected_fg.is_some();

    for row in 0..visible {
        queue!(out, MoveTo(0, (row + 1) as u16), Clear(ClearType::CurrentLine))?;
        match rows.get(row) {
            Some((line, true)) => {
                if has_custom_selected {
                    apply_colors(out, theme.selected_bg, theme.selected_fg)?;
                    queue!(out, Print(line), ResetColor)?;
                    apply_colors(out, theme.normal_bg, theme.normal_fg)?;
                } else {
                    queue!(
                        out,
                        SetAttribute(Attribute::Reverse),
                        Print(line),
                        SetAttribute(Attribute::Reset)
                    )?;
                }
            }
            Some((line, false)) => queue!(out, Print(line))?,
            None => queue!(out, Print(&blank))?,
        }
    }

    // ---- borda inferior
    let yb = (visible + 1) as u16;
    let bottom_bar = render_bar(
        &app.config,
        "BottomBar",
        &bar_ctx,
        inner,
        theme.corner,
        None,
        None,
    );
    queue!(
        out,
        MoveTo(0, yb),
        Clear(ClearType::CurrentLine),
        Print(bottom_bar)
    )?;

    // ---- ajuda (controlada por General.ShowKeys)
    if theme.show_keys {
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
        MoveTo(0, yb + 1 + help_rows as u16),
        Clear(ClearType::CurrentLine),
        Print(status.chars().take(w).collect::<String>()),
        SetAttribute(Attribute::Reset),
        ResetColor
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_ctx() -> BarContext {
        BarContext {
            selected: "2".into(),
            total: "15".into(),
            Dname: "explorer".into(),
            size: "1.5kb".into(),
            date: "2026-12-16".into(),
            time: "17:10:00".into(),
            entry_type: "File".into(),
            path: "C:\\Users\\lua\\explorer".into(),
            username: "lua".into(),
            version: "0.1.0".into(),
        }
    }

    #[test]
    fn renders_topbar_with_left_and_right_and_custom_corner() {
        let dir = std::env::temp_dir().join("artex_ui_bar_test_1");
        let path = dir.join("Config.ini");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(&path, "[TopBar]\nLeft = \"{path}\"\nRight = \"{min}/{total}\"\n").unwrap();
        let mut cfg = Config::with_default(&path, "");
        cfg.loadconfig().unwrap();

        let bar = render_bar(&cfg, "TopBar", &sample_ctx(), 40, '#', None, None);
        assert!(bar.starts_with("# C:\\Users\\lua\\explorer "));
        assert!(bar.ends_with(" 2/15 #"));
        assert_eq!(bar.chars().count(), 42);

        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn renders_bar_with_center_and_flags() {
        let dir = std::env::temp_dir().join("artex_ui_bar_test_2");
        let path = dir.join("Config.ini");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            &path,
            "[BottomBar]\nLeft = \"{username}\"\nCenter = \"{Dname} v{Version}\"\nRight = \"{size} {type}\"\n",
        )
        .unwrap();
        let mut cfg = Config::with_default(&path, "");
        cfg.loadconfig().unwrap();

        let bar = render_bar(&cfg, "BottomBar", &sample_ctx(), 50, '+', None, None);
        assert!(bar.starts_with("+ lua "));
        assert!(bar.contains(" explorer v0.1.0 "));
        assert!(bar.ends_with(" 1.5kb File +"));
        assert_eq!(bar.chars().count(), 52);

        let _ = std::fs::remove_dir_all(dir);
    }
}
