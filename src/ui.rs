//! Desenho da tela.

use std::collections::HashMap;
use std::env;
use std::fs;
use std::io::{self, BufRead, BufReader, Write};
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex, OnceLock};
use std::thread;
use std::time::{SystemTime, UNIX_EPOCH};

use crossterm::{
    cursor::{Hide, MoveTo},
    queue,
    style::{
        Attribute, Color, Print, ResetColor, SetAttribute, SetBackgroundColor, SetForegroundColor,
    },
    terminal::{self, Clear, ClearType},
};

use crate::shell::Output;

use crate::{
    app::{App, Entry, Mark, Mode},
    config::Config,
    lang,
    menu::Menu,
    util::{
        fit, fmt_size_with_precision, format_path_mode, parse_hex_color, short_path,
        system_date_time, trunc_start,
    },
};

/// Formato usado quando `[File] format` não existe no Config.ini (igual ao layout antigo).
const DEFAULT_FILE_FORMAT: &str = "{Fname} <R> {type} {size} {date} {$Intens + Intens} {bar}{%%}";

struct UiTheme {
    corner: char,
    selected_char: char,
    /// `[General] multpliselectedd`: char dos itens selecionados.
    multi_char: char,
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
    /// `[General] TerminalTransparancy = 1`: não pinta o fundo; usa o do terminal.
    transparent: bool,
}

/// Lê `[General] TerminalTransparancy` (1 = sim, 0 = não; padrão 0).
/// Também aceita a grafia `TerminalTransparency`. Fica `pub` para o editor nativo
/// e outros módulos poderem seguir a mesma regra.
pub fn terminal_transparent(cfg: &Config) -> bool {
    cfg.get_as::<u8>("General", "TerminalTransparancy")
        .or_else(|| cfg.get_as::<u8>("General", "TerminalTransparency"))
        .unwrap_or(0)
        != 0
}

fn output_rows(o: &Output, inner: usize, visible: usize) -> Vec<(String, bool)> {
    let state = match &o.exit {
        None => lang::t("ui.output.running").to_string(),
        Some(s) => s.clone(),
    };
    let head = format!(" $ {}  [{}]", o.title, state);
    let mut rows = vec![(format!("|{}|", fit(&head, inner)), false)];

    let live = o.live_line();
    let total = o.lines.len() + 1; // +1 = linha em andamento
    let end = total.saturating_sub(o.scroll);
    let start = end.saturating_sub(visible.saturating_sub(1));
    for i in start..end {
        let text = if i < o.lines.len() {
            o.lines[i].as_str()
        } else {
            live.as_str()
        };
        rows.push((format!("|{}|", fit(&format!(" {}", text), inner)), false));
    }
    rows
}

impl UiTheme {
    fn from_config(cfg: &Config) -> Self {
        let transparent = terminal_transparent(cfg);
        Self {
            corner: cfg
                .getconfig("General", "Corner")
                .and_then(|s| s.chars().next())
                .unwrap_or('+'),
            selected_char: cfg
                .getconfig("General", "selected")
                .and_then(|s| s.chars().next())
                .unwrap_or('*'),
            multi_char: cfg
                .getconfig("General", "multpliselected")
                .and_then(|s| s.chars().next())
                .unwrap_or('+'),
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
            // Transparente: ignora [Normal] Background (qualquer fundo explícito
            // fica opaco e esconde o desktop atrás do terminal).
            normal_bg: if transparent {
                None
            } else {
                parse_color(cfg.getconfig("Normal", "Background"))
            },
            normal_fg: parse_color(cfg.getconfig("Normal", "TextColor")),
            selected_bg: parse_color(cfg.getconfig("Selected", "Background")),
            selected_fg: parse_color(cfg.getconfig("Selected", "TextColor")),
            transparent,
        }
    }
}

fn parse_color(raw: Option<&str>) -> Option<Color> {
    let (r, g, b) = parse_hex_color(raw?)?;
    Some(Color::Rgb { r, g, b })
}

// ---------------------------------------------------------------------------
// {OS} e {PType}
// ---------------------------------------------------------------------------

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

// ---------------------------------------------------------------------------
// {$cava=N}: barras que se mexem com o som (usa o programa `cava`)
// ---------------------------------------------------------------------------

const CAVA_LEVELS: [char; 8] = ['▁', '▂', '▃', '▄', '▅', '▆', '▇', '█'];
const CAVA_MAX_BARS: usize = 64;

type CavaFrame = Arc<Mutex<Vec<u8>>>;

/// Inicia um `cava` em segundo plano que atualiza o quadro retornado.
/// Se o `cava` não existir, o quadro fica zerado.
fn start_cava(bars: usize) -> CavaFrame {
    let frame: CavaFrame = Arc::new(Mutex::new(vec![0; bars]));
    let conf = env::temp_dir().join(format!(
        "explorer-cava-{}-{}.conf",
        std::process::id(),
        bars
    ));
    let text = format!(
        "[general]\nbars = {bars}\nframerate = 30\n\n\
         [output]\nmethod = raw\nraw_target = /dev/stdout\ndata_format = ascii\n\
         ascii_max_range = 7\nchannels = mono\n"
    );
    if fs::write(&conf, text).is_err() {
        return frame;
    }
    let child = Command::new("cava")
        .arg("-p")
        .arg(&conf)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn();
    let Ok(mut child) = child else {
        return frame;
    };
    let Some(stdout) = child.stdout.take() else {
        return frame;
    };
    let shared = Arc::clone(&frame);
    thread::spawn(move || {
        // cada linha é um quadro: "0;3;7;...;"
        for line in BufReader::new(stdout).lines().map_while(Result::ok) {
            let values: Vec<u8> = line.split(';').filter_map(|v| v.parse().ok()).collect();
            if let Ok(mut f) = shared.lock() {
                *f = values;
            }
        }
        let _ = child.wait();
        if let Ok(mut f) = shared.lock() {
            f.clear();
        }
    });
    frame
}

/// Texto com exatamente `bars` colunas. Cada quantidade tem seu próprio `cava`.
fn cava_bars(bars: usize) -> String {
    static RUNNING: OnceLock<Mutex<HashMap<usize, CavaFrame>>> = OnceLock::new();
    let frame = {
        let Ok(mut map) = RUNNING.get_or_init(Default::default).lock() else {
            return String::new();
        };
        Arc::clone(map.entry(bars).or_insert_with(|| start_cava(bars)))
    };
    let values = frame.lock().map(|f| f.clone()).unwrap_or_default();
    (0..bars)
        .map(|i| CAVA_LEVELS[usize::from(values.get(i).copied().unwrap_or(0).min(7))])
        .collect()
}

/// Troca {OS}, {PType} e {$cava=N}. Vale para as barras e para a lista.
fn expand_system(template: &str) -> String {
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

struct BarContext {
    index: String,
    selected: String,
    total: String,
    dname: String,
    dps: String,
    size: String,
    date: String,
    time: String,
    entry_type: String,
    path: String,
    username: String,
    version: String,
    fname: String,
    day: String,
    monthy: String,
    year: String,
    intens: String,
    count: String,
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
        let dname = app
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
            Some(e) if e.is_parent => lang::t("ui.type.parent").into(),
            Some(e) if e.is_dir => lang::t("ui.type.folder").into(),
            Some(_) => lang::t("ui.type.file").into(),
            None => String::new(),
        };
        let (intens, count) = match selected {
            Some(e) if e.is_dir && !e.is_parent => match e.items {
                Some(n) => (lang::tf("ui.items", &[&n]), n.to_string()),
                None => ("-".into(), "-".into()),
            },
            _ => Default::default(),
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
            index: app.selected.to_string(),
            selected: pos.to_string(),
            total: total.to_string(),
            dname,
            size,
            date,
            time,
            entry_type,
            path,
            username,
            version: env!("CARGO_PKG_VERSION").to_string(),
            fname: env!("CARGO_PKG_NAME").to_string(),
            day,
            monthy,
            year,
            intens,
            count,
            dps: app.dps.to_string(),
        }
    }

    fn expand(&self, template: &str) -> String {
        let mut t = self.time.split(':');
        let (hh, mn, ss) = (
            t.next().unwrap_or(""),
            t.next().unwrap_or(""),
            t.next().unwrap_or(""),
        );
        expand_count(&expand_system(template), &self.count)
            .replace("{index}", &self.index)
            .replace("{selected}", &self.selected)
            .replace("{min}", &self.selected)
            .replace("{total}", &self.total)
            .replace("{Dname}", &self.dname)
            .replace("{size}", &self.size)
            .replace("{date}", &self.date)
            .replace("{type}", &self.entry_type)
            .replace("{path}", &self.path)
            .replace("{username}", &self.username)
            .replace("{version}", &self.version)
            .replace("{Intens}", &self.intens)
            .replace("{Fname}", &self.fname)
            .replace("{hh}", hh)
            .replace("{mn}", mn)
            .replace("{ss}", ss)
            .replace("{dd}", &self.day)
            .replace("{mm}", &self.monthy)
            .replace("{yy}", &self.year)
            .replace("{dps}", &self.dps)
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

/// Cores "normais" da tela. No modo transparente o fundo volta para o padrão do
/// terminal (SGR 49), assim kitty (`background_opacity`), foot (`alpha`), alacritty,
/// wezterm, ghostty, konsole etc. aplicam a própria transparência. Isso vale também
/// para `Clear`, que apaga usando o fundo atual da célula.
fn apply_normal(out: &mut impl Write, theme: &UiTheme) -> io::Result<()> {
    if theme.transparent {
        queue!(out, SetBackgroundColor(Color::Reset))?;
        if let Some(c) = theme.normal_fg {
            queue!(out, SetForegroundColor(c))?;
        }
        Ok(())
    } else {
        apply_colors(out, theme.normal_bg, theme.normal_fg)
    }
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

/// Tags em um item de menu: {index}, {OS}, {PType}, {$cava=N} e <L> <C> <R>.
/// Com as marcas fora de ordem, elas ficam visíveis no próprio item.
fn menu_label(label: &str, index: usize, width: usize) -> String {
    let text = expand_system(label).replace("{index}", &index.to_string());
    let Ok([left, center, right]) = split_alignment(&text) else {
        return text;
    };
    let len = |s: &str| s.chars().count();
    let center = center.trim_end();
    let right_start = width.saturating_sub(len(&right));
    let center_start =
        (width.saturating_sub(len(center)) / 2).min(right_start.saturating_sub(len(center)));
    let mut line = left;
    if !center.is_empty() {
        line = format!("{line:<center_start$}{center}");
    }
    if !right.is_empty() {
        line = format!("{line:<right_start$}{right}");
    }
    line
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
            menu_label(&it.label, i, tw.saturating_sub(5 + (i + 1).to_string().len()))
        );
        v.push((boxed(&line, tw), sel));
    }
    v.push((boxed("", tw), false));
    v.push((boxed(lang::t("ui.menu_hint"), tw), false));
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
    parse_ymd_hms(&date, &time).map_or(0, |local| {
        ((local - now) as f64 / 900.0).round() as i64 * 900
    })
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
    index: String,
    name: String,
    kind: String,
    hidden: String,
    size: String,
    items: String,
    /// Só o número de itens, para `{$Intens + texto}`.
    count: String,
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
    /// `{$Intens + texto}`: valor já montado + largura da coluna.
    Owned(String, usize),
}

/// `$Intens` -> "30"; `$Intens + presents` -> "30 presents". Sem número, fica vazio.
/// Devolve o texto e a largura da coluna.
fn count_tag(tag: &str, count: &str) -> Option<(String, usize)> {
    let (var, word) = match tag.split_once('+') {
        Some((var, word)) => (var.trim(), word.trim()),
        None => (tag.trim(), ""),
    };
    if var != "$Intens" {
        return None;
    }
    let text = if count.is_empty() || word.is_empty() {
        count.to_string()
    } else {
        format!("{count} {word}")
    };
    // 5 dígitos, mais espaço e palavra se houver
    let extra = if word.is_empty() { 0 } else { 1 + word.chars().count() };
    Some((text, 5 + extra))
}

/// Troca `{$Intens}` e `{$Intens + texto}` nas barras.
fn expand_count(template: &str, count: &str) -> String {
    let mut text = template.to_string();
    let mut from = 0;
    while let Some(pos) = text[from..].find("{$Intens") {
        let open = from + pos;
        let Some(len) = text[open..].find('}') else {
            break;
        };
        let close = open + len;
        match count_tag(&text[open + 1..close], count) {
            Some((value, _)) => {
                text.replace_range(open..=close, &value);
                from = open + value.len();
            }
            None => from = close + 1,
        }
    }
    text
}

/// Resolve uma tag de linha. Tags: index, fname, type, hidden, size, intens, date, hh, mn, ss, dd, mm, yy, %%, bar.
fn row_tag<'a>(tag: &str, v: &'a RowValues) -> Option<(&'a str, Option<usize>)> {
    Some(match tag {
        "index" => (v.index.as_str(), Some(v.index.chars().count())),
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
    let filled = ((p / 100.0) * width as f64)
        .round()
        .clamp(0.0, width as f64) as usize;
    std::iter::repeat(fill)
        .take(filled)
        .chain(std::iter::repeat(empty).take(width - filled))
        .collect()
}

// ---------------------------------------------------------------------------
// <L> <C> <R>: posição do texto (só nas linhas da lista)
// ---------------------------------------------------------------------------

/// Separa o formato em (esquerda, centro, direita). As marcas são opcionais, mas
/// têm que seguir a ordem `<L>` `<C>` `<R>`: não dá para voltar.
fn split_alignment(fmt: &str) -> Result<[String; 3], &'static str> {
    const MARKERS: [&str; 3] = ["<L>", "<C>", "<R>"];
    let mut parts: [String; 3] = Default::default();
    let mut current = 0;
    let mut rest = fmt;
    loop {
        let next = MARKERS
            .iter()
            .enumerate()
            .filter_map(|(order, m)| rest.find(m).map(|pos| (pos, order)))
            .min();
        let Some((pos, order)) = next else {
            parts[current].push_str(rest);
            return Ok(parts);
        };
        if order < current {
            return Err("[File] format: wrong order, use <L> <C> <R>");
        }
        parts[current].push_str(&rest[..pos]);
        rest = &rest[pos + MARKERS[order].len()..];
        // o espaço logo depois de <C> e <R> não conta para o alinhamento
        if order > 0 {
            rest = rest.trim_start();
        }
        current = order;
    }
}

/// Monta o miolo da linha com `total` colunas, respeitando `<L>`, `<C>` e `<R>`.
/// Com erro no formato, as marcas são ignoradas (o erro aparece no status).
fn render_row(fmt: &str, v: &RowValues, total: usize) -> String {
    let [left, center, right] = split_alignment(fmt).unwrap_or_else(|_| {
        let plain = fmt.replace("<L>", "").replace("<C>", "").replace("<R>", "");
        [plain, String::new(), String::new()]
    });
    // centro e direita usam a largura natural; a esquerda preenche o que sobrar
    let center = render_part(center.trim_end(), v, None);
    let right = render_part(&right, v, None);
    let center_w = center.chars().count();
    let right_start = total.saturating_sub(right.chars().count());
    let center_start = (total.saturating_sub(center_w) / 2).min(right_start.saturating_sub(center_w));
    let limit = if center.is_empty() {
        right_start
    } else {
        center_start
    };

    let mut body = render_part(&left, v, Some(limit));
    if !center.is_empty() {
        body = format!("{body:<center_start$}{center}");
    }
    if !right.is_empty() {
        body = format!("{body:<right_start$}{right}");
    }
    fit(&body, total)
}

/// Monta um trecho: cada tag ocupa uma coluna de largura fixa (alinhada entre as
/// linhas). `{Fname}` tem a largura do maior nome, cortada se passar de `space`.
fn render_part(fmt: &str, v: &RowValues, space: Option<usize>) -> String {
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
        if let Some((text, width)) = count_tag(name, &v.count) {
            if !lit.is_empty() {
                segs.push(RowSeg::Lit(std::mem::take(&mut lit)));
            }
            segs.push(RowSeg::Owned(text, width));
            rest = &after[close + 1..];
            continue;
        }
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
            RowSeg::Owned(_, w) => fixed += *w,
        }
    }
    let flex_w = space.map(|w| (w.saturating_sub(fixed) / flex.max(1)).max(8));

    let mut body = String::new();
    for s in &segs {
        match s {
            RowSeg::Lit(t) => body.push_str(t),
            RowSeg::Tag(val, Some(w)) => body.push_str(&fit(val, *w)),
            RowSeg::Tag(val, None) => match flex_w {
                Some(w) => body.push_str(&fit(val, w.min(val.chars().count()))),
                None => body.push_str(val),
            },
            RowSeg::Owned(val, w) => body.push_str(&fit(val, *w)),
        }
    }
    body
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

    // {OS}, {PType} e {$cava=N} são iguais em todas as linhas
    let format = expand_system(&theme.file_format);
    // largura do {index}: a do maior índice, para alinhar
    let index_w = app.entries.len().saturating_sub(1).to_string().len();

    // todos os nomes com a largura do maior, para as colunas ficarem alinhadas
    let name_w = app
        .entries
        .iter()
        .map(|e| display_name(e).chars().count())
        .max()
        .unwrap_or(0);

    let mut v = Vec::new();
    for row in 0..visible {
        let idx = app.scroll + row;
        let Some(e) = app.entries.get(idx) else { break };
        let cur = if idx == app.selected {
            theme.selected_char
        } else {
            ' '
        };
        let mark = match app.mark_of(&e.path) {
            Some(Mark::Select) => theme.multi_char,
            Some(Mark::Copy) => 'C',
            Some(Mark::Cut) => 'X',
            Some(Mark::Delete) => 'D',
            None => ' ',
        };
        let size = match (e.is_dir, e.size) {
            (_, Some(s)) => fmt_size_with_precision(s, theme.max_float),
            (true, None) => "...".into(),
            _ => String::new(),
        };
        let items = match (e.is_dir, e.items) {
            (true, Some(n)) => lang::tf("ui.items", &[&n]),
            (true, None) => "-".into(),
            _ => String::new(),
        };
        let count = match (e.is_dir && !e.is_parent, e.items) {
            (true, Some(n)) => n.to_string(),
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
            index: format!("{idx:>index_w$}"),
            name: format!("{:<name_w$}", display_name(e)),
            kind: if e.is_dir {
                lang::t("ui.type.folder")
            } else {
                lang::t("ui.type.file")
            }
            .into(),
            hidden: if e.hidden {
                lang::t("ui.hidden.yes")
            } else {
                lang::t("ui.hidden.no")
            }
            .into(),
            size,
            items,
            count,
            date,
            time,
            percent: pct.map(fmt_percent).unwrap_or_default(),
            bar: make_bar(pct, theme.bar_width, theme.bar_fill, theme.bar_empty),
        };
        let line = format!(
            "| {}{} {} |",
            cur,
            mark,
            render_row(&format, &vals, total)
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

    apply_normal(out, &theme)?;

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
        Mode::Output(o) => output_rows(o, inner, visible),
        _ => list_rows(app, visible, w, &theme),
    };
    rows.truncate(visible);
    let blank = format!("|{}|", " ".repeat(inner));
    let has_custom_selected = theme.selected_bg.is_some() || theme.selected_fg.is_some();

    for row in 0..visible {
        queue!(
            out,
            MoveTo(0, (row + 1) as u16),
            Clear(ClearType::CurrentLine)
        )?;
        match rows.get(row) {
            Some((line, true)) => {
                if has_custom_selected {
                    apply_colors(out, theme.selected_bg, theme.selected_fg)?;
                    queue!(out, Print(line), ResetColor)?;
                    apply_normal(out, &theme)?;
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
        let help = lang::lines("help");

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
        Mode::Confirm { text, .. } => lang::tf("ui.confirm", &[&text]),
        _ => match split_alignment(&theme.file_format) {
            Err(error) => error.to_string(),
            Ok(_) => format!(
            "{}: {}  {}",
            lang::t("ui.selected"),
            app.marked.len(),
            app.status
            ),
        },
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