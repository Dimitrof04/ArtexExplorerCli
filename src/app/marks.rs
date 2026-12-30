//! Marcações: *, C, X e D.

use std::path::{Path, PathBuf};

use super::{App, Mark};

impl App {
    pub fn mark_of(&self, path: &Path) -> Option<Mark> {
        self.marked.iter().find(|(p, _)| p == path).map(|(_, m)| *m)
    }

    fn set_mark(&mut self, path: PathBuf, mark: Mark) {
        // *, C, X e D não se misturam: ao trocar de tipo, limpa o anterior
        self.marked.retain(|(_, m)| *m == mark);
        match self.marked.iter_mut().find(|(p, _)| *p == path) {
            Some(item) => item.1 = mark,
            None => self.marked.push((path, mark)),
        }
    }

    /// Espaço / Shift+C / X / D: marca o item do cursor; repetir a mesma tecla desmarca.
    pub(super) fn toggle_mark(&mut self, mark: Mark) {
        let Some(path) = self.current().map(|e| e.path.clone()) else {
            return;
        };
        if self.mark_of(&path) == Some(mark) {
            self.marked.retain(|(p, _)| *p != path);
        } else {
            self.set_mark(path, mark);
        }
    }

    /// Itens marcados com `*` ou com `kind`; se não houver nenhum, o item sob o cursor.
    pub fn targets(&self, kind: Mark) -> Vec<PathBuf> {
        let list: Vec<PathBuf> = self
            .marked
            .iter()
            .filter(|(_, m)| *m == Mark::Select || *m == kind)
            .map(|(p, _)| p.clone())
            .collect();
        if !list.is_empty() {
            return list;
        }
        self.current().map(|e| e.path.clone()).into_iter().collect()
    }

    /// C / X: a seleção `*` vira `C` ou `X` (pronta para colar).
    pub(super) fn to_clipboard(&mut self, kind: Mark) {
        for path in self.targets(kind) {
            self.set_mark(path, kind);
        }
    }
}
