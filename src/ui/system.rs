//! Tags {OS} e {PType}, e a expansão das tags de sistema.

use std::path::Path;
use std::process::Command;
use std::sync::{LazyLock, Mutex, Once, OnceLock};
use std::time::Duration;
use std::{env, fs, thread};

use sysinfo::{Disks, ProcessRefreshKind, ProcessesToUpdate, System};

use crate::config::Config;

use super::cava::{CAVA_MAX_BARS, cava_bars};

#[derive(Clone)]
struct Stats {
    cpu: String,
    gpu: String,
    ram: String,
    ram_mx: String,
    ssd: String,
    ssd_mx: String,
    thr: String,
    ps: String,
    cores: String,
}

impl Default for Stats {
    fn default() -> Self {
        let dash = || "-".to_string();
        Self {
            cpu: dash(),
            gpu: dash(),
            ram: dash(),
            ram_mx: dash(),
            ssd: dash(),
            ssd_mx: dash(),
            thr: dash(),
            ps: dash(),
            cores: dash(),
        }
    }
}

static STATS: LazyLock<Mutex<Stats>> = LazyLock::new(Mutex::default);

/// Devolve a última leitura. A coleta roda em outra thread, para não travar o desenho.
fn stats() -> Stats {
    static START: Once = Once::new();
    START.call_once(|| {
        thread::spawn(collect);
    });
    STATS.lock().map(|s| s.clone()).unwrap_or_default()
}

fn collect() {
    // no sysinfo 0.40 o construtor devolve Result
    let Ok(mut sys) = System::new() else {
        return;
    };
    let mut nvidia = true;
    // a primeira leitura de CPU só serve de base para a próxima
    sys.refresh_cpu_usage();

    loop {
        thread::sleep(Duration::from_secs(1));

        sys.refresh_cpu_usage();
        sys.refresh_memory();
        sys.refresh_processes_specifics(
            ProcessesToUpdate::All,
            true,
            ProcessRefreshKind::nothing().without_tasks(),
        );

        let processes = sys
            .processes()
            .values()
            .filter(|p| p.thread_kind().is_none())
            .count();
        let (ssd, ssd_mx) = disk_usage();

        let new = Stats {
            cpu: format!("{:.0}", sys.global_cpu_usage()),
            gpu: gpu_usage(&mut nvidia),
            ram: gib(sys.used_memory()),
            ram_mx: gib(sys.total_memory()),
            ssd,
            ssd_mx,
            thr: sys.cpus().len().to_string(),
            ps: processes.to_string(),
            cores: System::physical_core_count()
                .into_iter()
                .next()
                .map_or_else(|| "-".to_string(), |n| n.to_string()),
        };

        if let Ok(mut s) = STATS.lock() {
            *s = new;
        }
    }
}

fn gib(bytes: u64) -> String {
    format!("{:.1}", bytes as f64 / 1_073_741_824.0)
}

/// Uso e tamanho do disco do sistema.
fn disk_usage() -> (String, String) {
    let root = Path::new(if cfg!(windows) { "C:\\" } else { "/" });
    let Ok(disks) = Disks::new_with_refreshed_list() else {
        return ("-".into(), "-".into());
    };
    disks
        .iter()
        .find(|d| d.mount_point() == root)
        .map(|d| {
            let used = d.total_space().saturating_sub(d.available_space());
            (gib(used), gib(d.total_space()))
        })
        .unwrap_or_else(|| ("-".into(), "-".into()))
}

/// Uso da GPU em %. NVIDIA usa o `nvidia-smi`; AMD no Linux usa o sysfs.
fn gpu_usage(nvidia: &mut bool) -> String {
    if *nvidia {
        let value = Command::new("nvidia-smi")
            .args(["--query-gpu=utilization.gpu", "--format=csv,noheader,nounits"])
            .output()
            .ok()
            .filter(|o| o.status.success())
            .and_then(|o| {
                String::from_utf8_lossy(&o.stdout)
                    .lines()
                    .next()?
                    .trim()
                    .parse::<u8>()
                    .ok()
            });
        match value {
            Some(v) => return v.to_string(),
            // sem NVIDIA: não tenta de novo
            None => *nvidia = false,
        }
    }

    fs::read_dir("/sys/class/drm")
        .into_iter()
        .flatten()
        .flatten()
        .find_map(|e| {
            fs::read_to_string(e.path().join("device/gpu_busy_percent"))
                .ok()?
                .trim()
                .parse::<u8>()
                .ok()
        })
        .map_or_else(|| "-".to_string(), |v| v.to_string())
}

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

/// Troca as tags de sistema e {$cava=N}. Vale para as barras e para a lista.
pub(super) fn expand_system(template: &str) -> String {
    let mut text = template
        .replace("{OS}", os_name())
        .replace("{PType}", &cpu_type());

    let s = stats();
    text = text
        .replace("{Cpu}", &s.cpu)
        .replace("{CpuMx}", "100")
        .replace("{Gpu}", &s.gpu)
        .replace("{GpuMx}", "100")
        .replace("{Ram}", &s.ram)
        .replace("{RamMx}", &s.ram_mx)
        .replace("{Ssd}", &s.ssd)
        .replace("{SsdMx}", &s.ssd_mx)
        .replace("{Thr}", &s.thr)
        .replace("{Ps}", &s.ps)
        .replace("{Cores}", &s.cores);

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
#[allow(dead_code)]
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