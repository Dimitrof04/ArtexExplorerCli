//! Data dos arquivos (sem depender de crates externas).

use std::fs;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::app::Entry;
use crate::util::system_date_time;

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
pub(super) fn local_offset_secs() -> i64 {
    let (date, time) = system_date_time();
    let now = unix_secs(SystemTime::now());
    parse_ymd_hms(&date, &time).map_or(0, |local| {
        ((local - now) as f64 / 900.0).round() as i64 * 900
    })
}

/// Data e hora de modificação do arquivo/pasta (vazio se não der para ler ou for o "..").
pub(super) fn entry_date_time(e: &Entry, offset: i64) -> (String, String) {
    if e.is_parent {
        return Default::default();
    }
    fs::metadata(&e.path)
        .and_then(|m| m.modified())
        .map(|t| fmt_unix(unix_secs(t) + offset))
        .unwrap_or_default()
}
