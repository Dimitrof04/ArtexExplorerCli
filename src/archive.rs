//! Empacotar / descompactar: .zip e .tar.gz (também lê .tgz).

use std::{
    collections::HashSet,
    ffi::OsStr,
    fs::{self, File},
    io::{self, BufReader, BufWriter, Seek, Write},
    path::{Path, PathBuf},
};

use zip::{CompressionMethod, ZipWriter, write::SimpleFileOptions};

use crate::fsops::unique_dest;

#[derive(Clone, Copy, Debug)]
pub enum Kind {
    Zip,
    TarGz,
}

impl Kind {
    pub fn ext(self) -> &'static str {
        match self {
            Kind::Zip => ".zip",
            Kind::TarGz => ".tar.gz",
        }
    }
}

pub fn is_archive(p: &Path) -> bool {
    let n = p
        .file_name()
        .map(|n| n.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    n.ends_with(".zip") || n.ends_with(".tar.gz") || n.ends_with(".tgz")
}

fn zip_err(e: zip::result::ZipError) -> io::Error {
    io::Error::other(e.to_string())
}

/// Junta todos os itens em um único `.zip` ou `.tar.gz` dentro de `dest_dir`.
/// Um item só: usa o nome dele. Vários: usa o nome da pasta. Retorna o caminho criado.
pub fn pack(srcs: &[PathBuf], dest_dir: &Path, kind: Kind) -> io::Result<PathBuf> {
    let first = srcs
        .first()
        .ok_or_else(|| io::Error::other("nada selecionado"))?;
    // se a pasta de destino está dentro de algo que vai ser empacotado,
    // cria o pacote do lado de fora (senão ele empacotaria a si mesmo)
    let mut dest_dir = dest_dir;
    while let Some(src) = srcs.iter().find(|s| dest_dir.starts_with(s)) {
        dest_dir = src
            .parent()
            .ok_or_else(|| io::Error::other("sem pasta pai"))?;
    }
    let base = if srcs.len() == 1 {
        first.file_name()
    } else {
        dest_dir.file_name()
    };
    let mut out_name = base.unwrap_or(OsStr::new("arquivos")).to_os_string();
    out_name.push(kind.ext());
    let out = unique_dest(dest_dir, &out_name, false);

    let res = entry_names(srcs).and_then(|items| match kind {
        Kind::Zip => pack_zip(&items, &out),
        Kind::TarGz => pack_tar_gz(&items, &out),
    });
    if res.is_err() {
        let _ = fs::remove_file(&out);
    }
    res.map(|_| out)
}

/// Nome de cada item dentro do pacote. Repetidos (de pastas diferentes) viram `2_nome`, `3_nome`...
fn entry_names(srcs: &[PathBuf]) -> io::Result<Vec<(&Path, String)>> {
    let mut used = HashSet::new();
    let mut items = Vec::new();
    for src in srcs {
        let base = src
            .file_name()
            .ok_or_else(|| io::Error::other("nome inválido"))?
            .to_string_lossy()
            .to_string();
        let mut name = base.clone();
        let mut n = 2;
        while !used.insert(name.to_lowercase()) {
            name = format!("{n}_{base}");
            n += 1;
        }
        items.push((src.as_path(), name));
    }
    Ok(items)
}

fn pack_zip(items: &[(&Path, String)], out: &Path) -> io::Result<()> {
    let mut zw = ZipWriter::new(BufWriter::new(File::create(out)?));
    for (src, name) in items {
        add_zip(&mut zw, src, name)?;
    }
    let mut w = zw.finish().map_err(zip_err)?;
    w.flush()
}

fn add_zip<W: Write + Seek>(zw: &mut ZipWriter<W>, path: &Path, name: &str) -> io::Result<()> {
    let meta = fs::symlink_metadata(path)?;
    let ft = meta.file_type();
    if ft.is_symlink() {
        return Ok(());
    }
    #[cfg_attr(not(unix), allow(unused_mut))]
let mut opts = SimpleFileOptions::default()
    .compression_method(CompressionMethod::Deflated)
    .large_file(meta.len() > u32::MAX as u64);
#[cfg(unix)]
{
    use std::os::unix::fs::PermissionsExt;
    opts = opts.unix_permissions(meta.permissions().mode() & 0o7777);
}
    if ft.is_dir() {
        zw.add_directory(format!("{}/", name), opts).map_err(zip_err)?;
        for e in fs::read_dir(path)? {
            let e = e?;
            let child = format!("{}/{}", name, e.file_name().to_string_lossy());
            add_zip(zw, &e.path(), &child)?;
        }
    } else {
        zw.start_file(name, opts).map_err(zip_err)?;
        io::copy(&mut File::open(path)?, zw)?;
    }
    Ok(())
}

fn pack_tar_gz(items: &[(&Path, String)], out: &Path) -> io::Result<()> {
    let enc = flate2::write::GzEncoder::new(
        BufWriter::new(File::create(out)?),
        flate2::Compression::default(),
    );
    let mut tb = tar::Builder::new(enc);
    tb.follow_symlinks(false);
    for (src, name) in items {
        if fs::symlink_metadata(src)?.is_dir() {
            tb.append_dir_all(name, src)?;
        } else {
            tb.append_path_with_name(src, name)?;
        }
    }
    let enc = tb.into_inner()?;
    let mut w = enc.finish()?;
    w.flush()
}

/// Descompacta para uma pasta nova (nome do arquivo sem a extensão) ao lado do arquivo.
pub fn unpack(archive: &Path) -> io::Result<PathBuf> {
    let dir = archive
        .parent()
        .ok_or_else(|| io::Error::other("sem pasta pai"))?;
    let fname = archive
        .file_name()
        .ok_or_else(|| io::Error::other("nome inválido"))?
        .to_string_lossy()
        .to_string();
    let lower = fname.to_lowercase();
    let mut stem = fname.clone();
    for suf in [".tar.gz", ".tgz", ".zip"] {
        if lower.ends_with(suf) {
            stem = fname[..fname.len() - suf.len()].to_string();
            break;
        }
    }
    if stem.is_empty() {
        stem = "extraido".into();
    }
    let dest = unique_dest(dir, OsStr::new(&stem), true);
    fs::create_dir(&dest)?;

    let res: io::Result<()> = if lower.ends_with(".zip") {
        zip::ZipArchive::new(BufReader::new(File::open(archive)?))
            .map_err(zip_err)
            .and_then(|mut z| z.extract(&dest).map_err(zip_err))
    } else {
        let dec = flate2::read::GzDecoder::new(BufReader::new(File::open(archive)?));
        tar::Archive::new(dec).unpack(&dest)
    };
    if res.is_err() {
        let _ = fs::remove_dir_all(&dest);
    }
    res.map(|_| dest)
}