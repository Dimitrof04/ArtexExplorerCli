//! Operações no sistema de arquivos: copiar, mover, apagar, renomear, criar.

use std::{
    ffi::OsStr,
    fs, io,
    path::{Path, PathBuf},
};

pub fn copy_recursive(src: &Path, dst: &Path) -> io::Result<()> {
    let meta = fs::symlink_metadata(src)?;
    if meta.file_type().is_dir() {
        fs::create_dir_all(dst)?;
        for e in fs::read_dir(src)? {
            let e = e?;
            copy_recursive(&e.path(), &dst.join(e.file_name()))?;
        }
    } else {
        fs::copy(src, dst)?;
    }
    Ok(())
}

pub fn remove_any(p: &Path) -> io::Result<()> {
    let meta = fs::symlink_metadata(p)?;
    if meta.file_type().is_dir() {
        fs::remove_dir_all(p)
    } else {
        fs::remove_file(p)
    }
}

/// Destino livre dentro de `dest_dir`: nome, nome_copy, nome_copy2...
pub fn unique_dest(dest_dir: &Path, name: &OsStr, is_dir: bool) -> PathBuf {
    let first = dest_dir.join(name);
    if !first.exists() {
        return first;
    }
    let p = Path::new(name);
    let (stem, ext) = if is_dir {
        (name.to_string_lossy().to_string(), String::new())
    } else {
        (
            p.file_stem()
                .map(|s| s.to_string_lossy().to_string())
                .unwrap_or_default(),
            p.extension()
                .map(|e| format!(".{}", e.to_string_lossy()))
                .unwrap_or_default(),
        )
    };
    let mut n = 1;
    loop {
        let suffix = if n == 1 {
            "_copy".to_string()
        } else {
            format!("_copy{}", n)
        };
        let cand = dest_dir.join(format!("{}{}{}", stem, suffix, ext));
        if !cand.exists() {
            return cand;
        }
        n += 1;
    }
}

fn check_not_inside(src: &Path, dest_dir: &Path) -> io::Result<()> {
    if src.is_dir() && dest_dir.starts_with(src) {
        return Err(io::Error::other(
            "não dá para colocar uma pasta dentro dela mesma",
        ));
    }
    Ok(())
}

pub fn copy_into(src: &Path, dest_dir: &Path) -> io::Result<()> {
    check_not_inside(src, dest_dir)?;
    let name = src
        .file_name()
        .ok_or_else(|| io::Error::other("nome inválido"))?;
    let target = unique_dest(dest_dir, name, src.is_dir());
    copy_recursive(src, &target)
}

pub fn move_into(src: &Path, dest_dir: &Path) -> io::Result<()> {
    if src.parent() == Some(dest_dir) {
        return Ok(()); // já está lá
    }
    check_not_inside(src, dest_dir)?;
    let name = src
        .file_name()
        .ok_or_else(|| io::Error::other("nome inválido"))?;
    let target = unique_dest(dest_dir, name, src.is_dir());
    if fs::rename(src, &target).is_err() {
        // provavelmente outro disco: copia e apaga
        copy_recursive(src, &target)?;
        remove_any(src)?;
    }
    Ok(())
}

/// Liga/desliga um caminho numa lista. Retorna true se foi adicionado.
// pub fn toggle(list: &mut Vec<PathBuf>, p: &Path) -> bool {
//     if let Some(i) = list.iter().position(|x| x == p) {
//         list.remove(i);
//         false
//     } else {
//         list.push(p.to_path_buf());
//         true
//     }
// }

pub fn rename_in_place(path: &Path, new_name: &str) -> io::Result<PathBuf> {
    let new = new_name.trim();
    if new.is_empty() || new.contains('/') || new.contains('\\') {
        return Err(io::Error::other("nome inválido"));
    }
    let dest = path
        .parent()
        .ok_or_else(|| io::Error::other("sem pasta pai"))?
        .join(new);
    if dest == path {
        return Ok(dest);
    }
    let same_ignoring_case =
        path.to_string_lossy().to_lowercase() == dest.to_string_lossy().to_lowercase();
    if dest.exists() && !same_ignoring_case {
        return Err(io::Error::new(
            io::ErrorKind::AlreadyExists,
            "já existe um item com esse nome",
        ));
    }
    fs::rename(path, &dest)?;
    Ok(dest)
}

/// Cria arquivo vazio, ou pasta se o nome terminar com / ou \.
pub fn create_new(dir: &Path, name: &str) -> io::Result<PathBuf> {
    let name = name.trim();
    let is_dir = name.ends_with('/') || name.ends_with('\\');
    let clean = name.trim_end_matches(['/', '\\']);
    if clean.is_empty() || clean.contains('/') || clean.contains('\\') || clean == "." || clean == ".." {
        return Err(io::Error::other("nome inválido"));
    }
    let p = dir.join(clean);
    if is_dir {
        fs::create_dir(&p)?;
    } else {
        fs::File::create_new(&p)?;
    }
    Ok(p)
}