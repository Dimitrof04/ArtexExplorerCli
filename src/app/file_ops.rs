//! Operações de arquivo: apagar e colar.

use std::{fs, path::PathBuf};

use super::{App, Mark};
use crate::{fsops, lang};

impl App {
    pub(super) fn do_delete(&mut self, paths: Vec<PathBuf>) {
        let mut ok = 0;
        let mut erros = Vec::new();
        for p in &paths {
            match fsops::remove_any(p) {
                Ok(_) => ok += 1,
                Err(e) => erros.push(format!("{}: {}", p.display(), e)),
            }
        }

        // tira das listas o que não existe mais (inclusive o que estava dentro de pasta apagada)
        self.marked.retain(|(p, _)| fs::symlink_metadata(p).is_ok());

        self.status = if erros.is_empty() {
            lang::tf("status.ok.deleted", &[&ok])
        } else {
            lang::tf(
                "status.error.deleted_with_errors",
                &[&ok, &erros.len(), &erros[0]],
            )
        };
        self.invalidate_and_reload();
    }

    pub(super) fn paste(&mut self) {
        let items: Vec<(PathBuf, Mark)> = self
            .marked
            .iter()
            .filter(|(_, m)| matches!(m, Mark::Copy | Mark::Cut))
            .cloned()
            .collect();
        if items.is_empty() {
            self.status = lang::t("status.info.nothing_to_paste").into();
            return;
        }
        let dest = self.cwd.clone();
        let (mut copied, mut moved, mut errs) = (0, 0, Vec::new());
        for (src, mark) in items {
            let res = if mark == Mark::Cut {
                fsops::move_into(&src, &dest).map(|_| moved += 1)
            } else {
                fsops::copy_into(&src, &dest).map(|_| copied += 1)
            };
            if let Err(e) = res {
                errs.push(format!("{}: {}", src.display(), e));
            }
        }
        // o que foi movido (ou não existe mais) sai da lista; o C fica para colar de novo
        self.marked.retain(|(p, _)| fs::symlink_metadata(p).is_ok());
        self.invalidate_and_reload();
        self.status = if errs.is_empty() {
            lang::tf("status.ok.pasted", &[&copied, &moved])
        } else {
            lang::tf(
                "status.error.pasted_with_errors",
                &[&copied, &moved, &errs[0]],
            )
        };
    }
}
