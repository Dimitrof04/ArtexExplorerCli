//! Desenho da tela.

use std::env;
use std::fs;
use std::io::{self, Write};
use std::time::{SystemTime, UNIX_EPOCH};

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

/// Formato usado quando `[File] format` não existe no Config.ini (igual ao layout antigo).
const DEFAULT_FILE_FORMAT: &str = "{Fname} {type} {hidden} {size} {Intens}";

struct UiTheme {
    corner: char,
    selected_char: char,
    show_keys: bool,
    max_float: usize,
    mode: String,
    file_format: String,
    bar_fill: char,
    bar_empty: char,
    bar_width: usize,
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
            file_format: cfg
                .getconfig("File", "format")
                .filter(|s| !s.trim().is_empty())
                .unwrap_or(DEFAULT_FILE_FORMAT)
                .to_string(),
            bar_fill: cfg
                .getconfig("General", "BarFill")
                .and_then(|s| s.chars().next())
                .unwrap_or('#'),
            bar_empty: cfg
                .getconfig("General", "BarEmpty")
                .and_then(|s| s.chars().next())
                .unwrap_or('-'),
            bar_width: cfg
                .get_as::<usize>("General", "BarWidth")
                .filter(|w| (1..=100).contains(w))
                .unwrap_or(10),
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
    Fname: String,
    day: String,
    monthy: String,
    year: String,
    Intens: String,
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
        let mut ymd = date.split('-');
        let year = ymd.next().unwrap_or_default().to_string();
        let monthy = ymd.next().unwrap_or_default().to_string();
        let day = ymd.next().unwrap_or_default().to_string();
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
            Fname: env!("CARGO_PKG_NAME").to_string(),
            day,
            monthy,
            year,
            Intens: env!("CARGO_PKG_VERSION").to_string(),
        }
    }

    fn expand(&self, template: &str) -> String {
        let mut t = self.time.split(':');
        let (hh, mn, ss) = (
            t.next().unwrap_or(""),
            t.next().unwrap_or(""),
            t.next().unwrap_or(""),
        );
        template
            .replace("{selected}", &self.selected)
            .replace("{min}", &self.selected)
            .replace("{total}", &self.total)
            .replace("{Dname}", &self.Dname)
            .replace("{size}", &self.size)
            .replace("{date}", &self.date)
            .replace("{type}", &self.entry_type)
            .replace("{path}", &self.path)
            .replace("{username}", &self.username)
            .replace("{version}", &self.version)
            // A1.1 Flags
            .replace("{Intens}", &self.Intens)
            .replace("{Fname}", &self.Fname)
            .replace("{hh}", hh)
            .replace("{mn}", mn)
            .replace("{ss}", ss)
            .replace("{dd}", &self.day)
            .replace("{mm}", &self.monthy)
            .replace("{yy}", &self.year)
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

// ---------------------------------------------------------------------------
// Data dos arquivos (sem depender de crates externas)
// ---------------------------------------------------------------------------

/// Dias desde 1970-01-01 -> (ano, mês, dia). Algoritmo "civil_from_days" (H. Hinnant).
fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = (if mp < 10 { mp + 3 } else { mp - 9 }) as u32;
    let y = yoe + era * 400;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

/// (ano, mês, dia) -> dias desde 1970-01-01. Inverso de `civil_from_days`.
fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y.rem_euclid(400);
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// Segundos Unix (pode ser negativo) -> ("YYYY-MM-DD", "HH:MM:SS").
fn fmt_unix(secs: i64) -> (String, String) {
    let (y, m, d) = civil_from_days(secs.div_euclid(86_400));
    let rem = secs.rem_euclid(86_400);
    (
        format!("{y:04}-{m:02}-{d:02}"),
        format!("{:02}:{:02}:{:02}", rem / 3600, rem % 3600 / 60, rem % 60),
    )
}

fn unix_secs(t: SystemTime) -> i64 {
    match t.duration_since(UNIX_EPOCH) {
        Ok(d) => d.as_secs() as i64,
        Err(e) => -(e.duration().as_secs() as i64),
    }
}

/// "YYYY-MM-DD" + "HH:MM:SS" -> segundos (tratando como se fosse UTC).
fn parse_ymd_hms(date: &str, time: &str) -> Option<i64> {
    let mut d = date.split('-').map(|p| p.trim().parse::<i64>().ok());
    let (y, m, day) = (d.next()??, d.next()??, d.next()??);
    let mut t = time.split(':').map(|p| p.trim().parse::<i64>().ok());
    let (hh, mm, ss) = (t.next()??, t.next()??, t.next()??);
    Some(days_from_civil(y, m, day) * 86_400 + hh * 3600 + mm * 60 + ss)
}

/// Deslocamento do fuso local em segundos, descoberto comparando o relógio local
/// (`system_date_time`) com o UTC. Arredonda para 15 min para absorver o intervalo
/// entre as duas leituras. Se algo falhar, devolve 0 (UTC).
fn local_offset_secs() -> i64 {
    let (date, time) = system_date_time();
    let now = unix_secs(SystemTime::now());
    parse_ymd_hms(&date, &time).map_or(0, |local| ((local - now) as f64 / 900.0).round() as i64 * 900)
}

/// Data e hora de modificação do arquivo/pasta (vazio se não der para ler ou for o "..").
fn entry_date_time(e: &Entry, offset: i64) -> (String, String) {
    if e.is_parent {
        return Default::default();
    }
    fs::metadata(&e.path)
        .and_then(|m| m.modified())
        .map(|t| fmt_unix(unix_secs(t) + offset))
        .unwrap_or_default()
}

// ---------------------------------------------------------------------------
// Linhas da lista, guiadas por `[File] format`
// ---------------------------------------------------------------------------

/// Valores de uma linha da lista, já como texto.
struct RowValues {
    name: String,
    kind: String,
    hidden: String,
    size: String,
    items: String,
    date: String,
    time: String,
    percent: String,
    bar: String,
}

/// Tags de `[File] format` que dependem da data do arquivo.
const DATE_TAGS: [&str; 7] = ["{date}", "{hh}", "{mn}", "{ss}", "{dd}", "{mm}", "{yy}"];

/// Tags de `[File] format` que dependem do tamanho relativo ao diretório.
const PERCENT_TAGS: [&str; 2] = ["{%%}", "{bar}"];

enum RowSeg<'a> {
    Lit(String),
    /// Valor + largura fixa da coluna (`None` = coluna flexível, usada pelo nome).
    Tag(&'a str, Option<usize>),
}

/// Resolve uma tag de linha. Tags: Fname, type, hidden, size, Intens, date, hh, mn, ss, dd, mm, yy, %%, bar.
fn row_tag<'a>(tag: &str, v: &'a RowValues) -> Option<(&'a str, Option<usize>)> {
    Some(match tag {
        "Fname" => (v.name.as_str(), None),
        "type" => (v.kind.as_str(), Some(8)),
        "hidden" => (v.hidden.as_str(), Some(8)),
        "size" => (v.size.as_str(), Some(10)),
        "Intens" => (v.items.as_str(), Some(10)),
        "date" => (v.date.as_str(), Some(10)),
        "hh" => (v.time.split(':').next().unwrap_or(""), Some(2)),
        "mn" => (v.time.split(':').nth(1).unwrap_or(""), Some(2)),
        "ss" => (v.time.split(':').nth(2).unwrap_or(""), Some(2)),
        "%%" => (v.percent.as_str(), Some(5)),
        "bar" => (v.bar.as_str(), Some(v.bar.chars().count())),
        "dd" => (v.date.split('-').nth(2).unwrap_or(""), Some(2)),
        "mm" => (v.date.split('-').nth(1).unwrap_or(""), Some(2)),
        "yy" => (v.date.split('-').next().unwrap_or(""), Some(4)),
        _ => return None,
    })
}

/// "50%" (ou "<1%" para tamanhos muito pequenos, porém não vazios).
fn fmt_percent(p: f64) -> String {
    if p > 0.0 && p < 1.0 {
        "<1%".into()
    } else {
        format!("{:.0}%", p)
    }
}

/// Barra com `width` células proporcional a `pct` (0..=100). Sem valor, só espaços
/// (mantém o alinhamento das colunas).
fn make_bar(pct: Option<f64>, width: usize, fill: char, empty: char) -> String {
    let Some(p) = pct else {
        return " ".repeat(width);
    };
    let filled = ((p / 100.0) * width as f64).round().clamp(0.0, width as f64) as usize;
    std::iter::repeat(fill)
        .take(filled)
        .chain(std::iter::repeat(empty).take(width - filled))
        .collect()
}

/// Monta o miolo da linha com `total` colunas: cada tag ocupa uma coluna de largura
/// fixa (alinhada entre as linhas) e `{Fname}` ocupa o espaço que sobrar.
fn render_row(fmt: &str, v: &RowValues, total: usize) -> String {
    let mut segs: Vec<RowSeg<'_>> = Vec::new();
    let mut lit = String::new();
    let mut rest = fmt;

    while let Some(open) = rest.find('{') {
        lit.push_str(&rest[..open]);
        let after = &rest[open + 1..];
        let Some(close) = after.find('}') else {
            // "{" sem fechamento: vira texto normal
            lit.push_str(&rest[open..]);
            rest = "";
            break;
        };
        let name = &after[..close];
        match row_tag(name, v) {
            Some((val, width)) => {
                if !lit.is_empty() {
                    segs.push(RowSeg::Lit(std::mem::take(&mut lit)));
                }
                segs.push(RowSeg::Tag(val, width));
            }
            // tag desconhecida: mantém o texto como escrito
            None => {
                lit.push('{');
                lit.push_str(name);
                lit.push('}');
            }
        }
        rest = &after[close + 1..];
    }
    lit.push_str(rest);
    if !lit.is_empty() {
        segs.push(RowSeg::Lit(lit));
    }

    let mut fixed = 0usize;
    let mut flex = 0usize;
    for s in &segs {
        match s {
            RowSeg::Lit(t) => fixed += t.chars().count(),
            RowSeg::Tag(_, Some(w)) => fixed += *w,
            RowSeg::Tag(_, None) => flex += 1,
        }
    }
    let flex_w = (total.saturating_sub(fixed) / flex.max(1)).max(8);

    let mut body = String::new();
    for s in &segs {
        match s {
            RowSeg::Lit(t) => body.push_str(t),
            RowSeg::Tag(val, Some(w)) => body.push_str(&fit(val, *w)),
            RowSeg::Tag(val, None) => body.push_str(&fit(val, flex_w)),
        }
    }
    fit(&body, total)
}

fn list_rows(app: &App, visible: usize, w: usize, theme: &UiTheme) -> Vec<(String, bool)> {
    // "| " + cursor + marca + " " ... " |"  => 7 colunas fora do miolo
    let total = w.saturating_sub(7);
    let needs_date = DATE_TAGS.iter().any(|t| theme.file_format.contains(t));
    let offset = if needs_date { local_offset_secs() } else { 0 };
    let needs_pct = PERCENT_TAGS.iter().any(|t| theme.file_format.contains(t));
    // soma dos tamanhos já conhecidos no diretório atual (sem o "..")
    let dir_total: f64 = if needs_pct {
        app.entries
            .iter()
            .filter(|e| !e.is_parent)
            .filter_map(|e| e.size)
            .map(|s| s as f64)
            .sum()
    } else {
        0.0
    };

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
        let (date, time) = if needs_date {
            entry_date_time(e, offset)
        } else {
            Default::default()
        };

        let pct = if needs_pct && !e.is_parent && dir_total > 0.0 {
            e.size.map(|s| s as f64 / dir_total * 100.0)
        } else {
            None
        };

        let vals = RowValues {
            name: display_name(e),
            kind: if e.is_dir { "Folder" } else { "File" }.into(),
            hidden: if e.hidden { "Hidden" } else { "Visible" }.into(),
            size,
            items,
            date,
            time,
            percent: pct.map(fmt_percent).unwrap_or_default(),
            bar: make_bar(pct, theme.bar_width, theme.bar_fill, theme.bar_empty),
        };
        let line = format!("| {}{} {} |", cur, mark, render_row(&theme.file_format, &vals, total));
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
            Fname: "filename".into(),
            day: "16".into(),
            monthy: "12".into(),
            year: "2026".into(),
            Intens: "0.1.0".into(),
            entry_type: "File".into(),
            path: "C:\\Users\\lua\\explorer".into(),
            username: "lua".into(),
            version: "A1.1".into(),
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

    fn sample_row() -> RowValues {
        RowValues {
            name: "main.rs".into(),
            kind: "File".into(),
            hidden: "Visible".into(),
            size: "1.5kb".into(),
            items: String::new(),
            date: "2026-12-16".into(),
            time: "17:10:00".into(),
            percent: "50%".into(),
            bar: "#####-----".into(),
        }
    }

    #[test]
    fn renders_time_parts_percent_and_bar() {
        let row = render_row("{Fname} {hh}:{mn}:{ss} {%%} {bar}", &sample_row(), 60);
        assert_eq!(row.chars().count(), 60);
        assert!(row.contains("17:10:00"));
        assert!(row.contains("50%"));
        assert!(row.contains("#####-----"));
        // {time} não existe mais nas linhas: fica como texto
        assert!(render_row("{time}", &sample_row(), 20).contains("{time}"));
    }

    #[test]
    fn builds_percent_and_bar() {
        assert_eq!(make_bar(Some(50.0), 10, '#', '-'), "#####-----");
        assert_eq!(make_bar(Some(100.0), 4, '#', '-'), "####");
        assert_eq!(make_bar(Some(0.0), 4, '#', '-'), "----");
        assert_eq!(make_bar(None, 4, '#', '-'), "    ");
        assert_eq!(fmt_percent(50.0), "50%");
        assert_eq!(fmt_percent(0.3), "<1%");
        assert_eq!(fmt_percent(0.0), "0%");
    }

    #[test]
    fn renders_file_row_with_custom_format() {
        let row = render_row("{Fname} {type} {size} {date} {Intens}", &sample_row(), 70);
        assert_eq!(row.chars().count(), 70);
        assert!(row.starts_with("main.rs"));
        assert!(row.contains("File"));
        assert!(row.contains("1.5kb"));
        assert!(row.contains("2026-12-16"));
    }

    #[test]
    fn row_format_keeps_unknown_tags_and_literals() {
        let row = render_row("[{Fname}] {foo} {dd}/{mm}/{yy}", &sample_row(), 60);
        assert!(row.contains("{foo}"));
        assert!(row.contains("16/12/2026"));
        assert!(row.starts_with("[main.rs"));
    }

    #[test]
    fn default_row_format_has_old_columns() {
        let row = render_row(DEFAULT_FILE_FORMAT, &sample_row(), 80);
        assert_eq!(row.chars().count(), 80);
        assert!(row.contains("File"));
        assert!(row.contains("Visible"));
        assert!(row.contains("1.5kb"));
    }

    #[test]
    fn converts_unix_seconds_to_date_and_time() {
        assert_eq!(fmt_unix(0), ("1970-01-01".into(), "00:00:00".into()));
        assert_eq!(fmt_unix(951_782_400), ("2000-02-29".into(), "00:00:00".into()));
        assert_eq!(fmt_unix(1_797_441_000), ("2026-12-16".into(), "17:10:00".into()));
        assert_eq!(parse_ymd_hms("2026-12-16", "17:10:00"), Some(1_797_441_000));
    }
}