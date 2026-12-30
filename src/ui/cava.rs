//! {$cava=N}: barras que se mexem com o som (usa o programa `cava`).

use std::collections::HashMap;
use std::{env, fs, thread};
use std::io::{BufRead, BufReader};
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex, OnceLock};

const CAVA_LEVELS: [char; 8] = ['▁', '▂', '▃', '▄', '▅', '▆', '▇', '█'];

pub(super) const CAVA_MAX_BARS: usize = 64;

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
pub(super) fn cava_bars(bars: usize) -> String {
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
