//! Barras superior e inferior e suas tags.

use std::env;

use crate::app::App;
use crate::config::Config;
use crate::lang;
use crate::util::{fmt_size_with_precision, format_path_mode, short_path, system_date_time, trunc_start};

use super::config::UiTheme;
use super::system::expand_system;
use super::tags::expand_count;

pub(super) struct BarContext {
    pub(super) index: String,
    pub(super) selected: String,
    pub(super) total: String,
    pub(super) dname: String,
    pub(super) dps: String,
    pub(super) size: String,
    pub(super) date: String,
    pub(super) time: String,
    pub(super) entry_type: String,
    pub(super) path: String,
    pub(super) username: String,
    pub(super) version: String,
    pub(super) fname: String,
    pub(super) day: String,
    pub(super) monthy: String,
    pub(super) year: String,
    pub(super) intens: String,
    pub(super) count: String,
}

impl BarContext {
    pub(super) fn from_app(app: &App, theme: &UiTheme) -> Self {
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

    pub(super) fn expand(&self, template: &str) -> String {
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

pub(super) fn render_bar(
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
