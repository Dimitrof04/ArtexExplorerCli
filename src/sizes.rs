//! Cálculo do tamanho das pastas em segundo plano (para a tela nunca travar).

use std::{
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
        mpsc::{self, Receiver, Sender},
    },
    thread,
};

pub struct Sizes {
    cache: HashMap<PathBuf, u64>,
    generation: Arc<AtomicU64>,
    tx: Sender<(PathBuf, u64)>,
    rx: Receiver<(PathBuf, u64)>,
}

impl Sizes {
    pub fn new() -> Self {
        let (tx, rx) = mpsc::channel();
        Sizes {
            cache: HashMap::new(),
            generation: Arc::new(AtomicU64::new(0)),
            tx,
            rx,
        }
    }

    pub fn get(&self, p: &Path) -> Option<u64> {
        self.cache.get(p).copied()
    }

    pub fn clear(&mut self) {
        self.cache.clear();
    }

    /// Cancela o trabalho anterior e calcula `todo` em segundo plano.
    pub fn restart(&mut self, todo: Vec<PathBuf>) {
        let mine = self.generation.fetch_add(1, Ordering::SeqCst) + 1;
        if todo.is_empty() {
            return;
        }
        let tx = self.tx.clone();
        let g = Arc::clone(&self.generation);
        thread::spawn(move || {
            for p in todo {
                match dir_size(&p, &g, mine) {
                    Some(s) => {
                        let _ = tx.send((p, s));
                    }
                    None => return,
                }
            }
        });
    }

    /// Recebe resultados prontos. true = algo novo chegou.
    pub fn poll(&mut self) -> bool {
        let mut changed = false;
        while let Ok((p, s)) = self.rx.try_recv() {
            self.cache.insert(p, s);
            changed = true;
        }
        changed
    }
}

/// Soma recursiva (sem seguir symlinks). Aborta (None) se a geração mudou.
fn dir_size(path: &Path, generation: &AtomicU64, mine: u64) -> Option<u64> {
    let mut total = 0u64;
    let mut stack = vec![path.to_path_buf()];
    while let Some(dir) = stack.pop() {
        if generation.load(Ordering::Relaxed) != mine {
            return None;
        }
        let Ok(rd) = fs::read_dir(&dir) else { continue };
        for e in rd.flatten() {
            let Ok(m) = e.metadata() else { continue };
            if m.is_dir() {
                stack.push(e.path());
            } else {
                total += m.len();
            }
        }
    }
    Some(total)
}
