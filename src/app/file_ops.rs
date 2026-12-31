//! Operações de arquivo: apagar, colar, renomear e criar.

use std::{
    ffi::OsStr,
    fs,
    io::ErrorKind,
    path::{Path, PathBuf},
};

use super::{App, Mark, Mode};
use crate::{
    fsops, lang,
    menu::{self, Conflict, PasteJob},
};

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

    /// Apagar vindo da linha de comando: caminhos relativos partem da pasta atual.
    pub(super) fn do_delete_cmd(&mut self, paths: Vec<PathBuf>) {
        let paths = paths
            .into_iter()
            .map(|p| if p.is_relative() { self.cwd.join(p) } else { p })
            .collect();
        self.do_delete(paths);
    }

    /// Caminho vazio renomeia o item selecionado.
    pub(super) fn do_rename(&mut self, path: PathBuf, text: &str) {
        let path = if path.as_os_str().is_empty() {
            let Some(e) = self.current() else { return };
            e.path.clone()
        } else if path.is_relative() {
            self.cwd.join(path)
        } else {
            path
        };
        match fsops::rename_in_place(&path, text) {
            Ok(dest) => {
                for (p, _) in &mut self.marked {
                    if *p == path {
                        *p = dest.clone();
                    }
                }
                self.sizes.clear();
                self.reload(Some(&dest));
                self.status = lang::t("status.ok.renamed").into();
            }
            Err(e) => self.status = lang::tf("status.error.generic", &[&e]),
        }
    }

    pub(super) fn do_new(&mut self, text: &str) {
        match fsops::create_new(&self.cwd, text) {
            Ok(p) => {
                self.reload(Some(&p));
                let shown = self.entries.iter().any(|e| e.path == p);
                self.status = if shown {
                    lang::t("status.ok.created").into()
                } else {
                    lang::t("status.ok.created_hidden").into()
                };
            }
            Err(e) => self.status = lang::tf("status.error.generic", &[&e]),
        }
    }

    pub(super) fn paste(&mut self) {
        let queue: Vec<(PathBuf, bool)> = self
            .marked
            .iter()
            .filter(|(_, m)| matches!(m, Mark::Copy | Mark::Cut))
            .map(|(p, m)| (p.clone(), *m == Mark::Cut))
            .collect();
        if queue.is_empty() {
            self.status = lang::t("status.info.nothing_to_paste").into();
            return;
        }
        let job = PasteJob {
            total_items: queue.len(),
            queue,
            dest: self.cwd.clone(),
            all: None,
            copied: 0,
            moved: 0,
            errs: Vec::new(),
        };
        self.run_paste(job, None);
    }

    /// Cola a fila; para e abre o menu quando há conflito sem resposta.
    pub(super) fn run_paste(&mut self, mut job: PasteJob, mut answer: Option<Conflict>) {
        if matches!(answer, Some(Conflict::CopyAll | Conflict::ReplaceAll)) {
            job.all = answer;
        }
        while let Some((src, cut)) = job.queue.first().cloned() {
            let Some(name) = src.file_name() else {
                job.queue.remove(0);
                continue;
            };
            let mut target = job.dest.join(name);
            let mut replace = false;

            if exists(&target) {
                let same = real_path(&src) == real_path(&target);
                // recortar e colar na mesma pasta: não há o que fazer
                if same && cut {
                    job.queue.remove(0);
                    continue;
                }
                match answer.take().or(job.all) {
                    None => {
                        let shown = name.to_string_lossy().into_owned();
                        self.marked.retain(|(p, _)| exists(p));
                        self.invalidate_and_reload();
                        self.mode = Mode::Menu(menu::paste_conflict_menu(&shown, job));
                        return;
                    }
                    Some(Conflict::Copy | Conflict::CopyAll) => {
                        target = copy_name(&job.dest, name);
                    }
                    Some(Conflict::Replace | Conflict::ReplaceAll) => {
                        // substituir um arquivo por ele mesmo: nada muda
                        if same {
                            job.queue.remove(0);
                            continue;
                        }
                        replace = true;
                    }
                }
            }

            job.queue.remove(0);
            match transfer(&src, cut, &job.dest, &target, replace) {
                Ok(()) if cut => job.moved += 1,
                Ok(()) => job.copied += 1,
                Err(e) => job.errs.push(format!("{}: {}", src.display(), e)),
            }
        }

        // o que foi movido (ou não existe mais) sai da lista; o C fica para colar de novo
        self.marked.retain(|(p, _)| exists(p));
        self.invalidate_and_reload();
        self.status = if job.errs.is_empty() {
            lang::tf("status.ok.pasted", &[&job.copied, &job.moved])
        } else {
            lang::tf(
                "status.error.pasted_with_errors",
                &[&job.copied, &job.moved, &job.errs[0]],
            )
        };
    }
}

fn exists(p: &Path) -> bool {
    fs::symlink_metadata(p).is_ok()
}

/// Resolve a pasta-mãe, sem seguir o link do próprio item.
fn real_path(p: &Path) -> PathBuf {
    match (p.parent(), p.file_name()) {
        (Some(dir), Some(name)) => fs::canonicalize(dir)
            .map(|d| d.join(name))
            .unwrap_or_else(|_| p.to_path_buf()),
        _ => p.to_path_buf(),
    }
}

/// main.rs -> main.rs.copy, main.rs.copy2, ...
fn copy_name(dest: &Path, name: &OsStr) -> PathBuf {
    let mut n = 1;
    loop {
        let mut new = name.to_os_string();
        new.push(".copy");
        if n > 1 {
            new.push(n.to_string());
        }
        let path = dest.join(new);
        if !exists(&path) {
            return path;
        }
        n += 1;
    }
}

/// Copia ou move `src` para `target` (dentro de `dest`).
/// Se o nome muda ou há substituição, passa antes por uma pasta temporária,
/// para o item antigo só sair depois que o novo chegou inteiro.
fn transfer(src: &Path, cut: bool, dest: &Path, target: &Path, replace: bool) -> Result<(), String> {
    let Some(name) = src.file_name() else {
        return Err("invalid path".into());
    };
    let real_src = real_path(src);
    let is_dir = fs::symlink_metadata(src).is_ok_and(|m| m.is_dir());
    let inside_itself = is_dir && fs::canonicalize(dest).is_ok_and(|d| d.starts_with(&real_src));
    let replaces_parent = replace && real_src.starts_with(real_path(target));
    if inside_itself || replaces_parent {
        return Err("source and destination overlap".into());
    }

    let send = |to: &Path| -> Result<(), String> {
        if cut {
            fsops::move_into(src, to).map(|_| ()).map_err(|e| e.to_string())
        } else {
            fsops::copy_into(src, to).map(|_| ()).map_err(|e| e.to_string())
        }
    };

    if !replace && target == dest.join(name) {
        return send(dest);
    }

    let mut n = 0;
    let tmp = loop {
        let tmp = dest.join(format!(".artex-paste-{}-{}", std::process::id(), n));
        match fs::create_dir(&tmp) {
            Ok(()) => break tmp,
            Err(e) if e.kind() == ErrorKind::AlreadyExists => n += 1,
            Err(e) => return Err(e.to_string()),
        }
    };

    if let Err(e) = send(&tmp) {
        if cut {
            // num mover que falhou, só apaga a pasta se estiver vazia
            let _ = fs::remove_dir(&tmp);
        } else {
            let _ = fsops::remove_any(&tmp);
        }
        return Err(e);
    }

    let staged = tmp.join(name);
    let mut backup_name = name.to_os_string();
    backup_name.push(".old");
    let backup = tmp.join(backup_name);

    let swap = || -> std::io::Result<()> {
        if replace {
            fs::rename(target, &backup)?;
        }
        if let Err(e) = fs::rename(&staged, target) {
            if replace {
                fs::rename(&backup, target)?;
            }
            return Err(e);
        }
        Ok(())
    };

    let result = swap().map_err(|e| e.to_string());
    // em caso de erro, devolve o recortado; nunca apaga o que não pôde voltar
    let safe_to_clean = match &result {
        Ok(()) => true,
        Err(_) => !exists(&backup) && (!cut || fs::rename(&staged, src).is_ok()),
    };
    if safe_to_clean {
        let _ = fsops::remove_any(&tmp);
    }
    result.map_err(|e| {
        if safe_to_clean {
            e
        } else {
            format!("{} ({})", e, tmp.display())
        }
    })
}
