//! A packaged Saber.exe carries an appended ZIP. Only the two pinned engine
//! files and license texts are unpacked, never a path supplied by the archive.
use ring::digest::{Context, SHA256};
use std::{
    fs::{self, File},
    io::{self, Read},
    os::windows::fs::MetadataExt,
    path::{Path, PathBuf},
    sync::OnceLock,
};
const MPV: &str = "0CDEA144D82472C0FA7B74E6184D30CBEA123D2BCAD9F4F8DEC9BDED4FCCB62A";
const FF: &str = "3AB4A9C404504EBFF6662D6A48661DB952F88EE7FB7D5949A711CAD7A763B2CF";
static ROOT: OnceLock<PathBuf> = OnceLock::new();
pub fn folder() -> &'static Path {
    ROOT.get().expect("Saber runtime initialized")
}
fn checksum(path: &Path) -> io::Result<String> {
    let mut file = File::open(path)?;
    let mut hash = Context::new(&SHA256);
    let mut buf = vec![0; 256 * 1024];
    loop {
        let n = file.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hash.update(&buf[..n]);
    }
    Ok(hash
        .finish()
        .as_ref()
        .iter()
        .map(|b| format!("{b:02X}"))
        .collect())
}
fn directory(path: &Path) -> io::Result<()> {
    fs::create_dir_all(path)?;
    if fs::symlink_metadata(path)?.file_attributes() & 0x400 != 0 {
        return Err(io::Error::other("Runtime folder is a link."));
    }
    Ok(())
}
fn unpack(
    zip: &mut zip::ZipArchive<File>,
    root: &Path,
    name: &str,
    expected: Option<&str>,
) -> io::Result<()> {
    let dest = root.join(name);
    if let Ok(meta) = fs::symlink_metadata(&dest) {
        if !meta.is_file() || meta.file_attributes() & 0x400 != 0 {
            return Err(io::Error::other("Unexpected runtime path."));
        }
        if let Some(hash) = expected
            && checksum(&dest)? == hash
        {
            return Ok(());
        }
    }
    let mut entry = zip.by_name(name)?;
    let limit = if expected.is_some() {
        320 * 1024 * 1024
    } else {
        8 * 1024 * 1024
    };
    if !entry.is_file() || entry.is_symlink() || entry.size() > limit {
        return Err(io::Error::other("Invalid runtime entry."));
    }
    let tmp = dest.with_extension(format!("{}.tmp", std::process::id()));
    let mut out = File::create_new(&tmp)?;
    let result = (|| {
        let n = io::copy(&mut entry.by_ref().take(limit + 1), &mut out)?;
        out.sync_all()?;
        drop(out);
        if n != entry.size() || expected.is_some_and(|s| checksum(&tmp).as_deref().ok() != Some(s))
        {
            return Err(io::Error::other(
                "Damaged Saber runtime. Download Saber.exe again.",
            ));
        }
        fs::rename(&tmp, &dest)
    })();
    if result.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    result
}
pub fn initialize() -> io::Result<()> {
    let exe = std::env::current_exe()?;
    let base = PathBuf::from(
        std::env::var_os("LOCALAPPDATA")
            .ok_or_else(|| io::Error::other("Missing local application data."))?,
    )
    .join("Saber");
    directory(&base)?;
    let cache = base.join("runtime");
    directory(&cache)?;
    let root = cache.join(format!("{}-{}", &MPV[..16], &FF[..16]));
    directory(&root)?;
    let mut zip = zip::ZipArchive::new(File::open(exe)?)
        .map_err(|_| io::Error::other("Run the single EXE built by package.ps1."))?;
    {
        let lock = File::options()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(root.join("cache.lock"))?;
        lock.lock()?;
        for (name, hash) in [("libmpv-2.dll", MPV), ("ffmpeg.exe", FF)] {
            unpack(&mut zip, &root, name, Some(hash))?;
        }
        for name in [
            "notices.txt",
            "mpv-gpl.txt",
            "mpv-copyright.txt",
            "LICENSE",
            "README.txt",
            "SOURCE.txt",
        ] {
            unpack(&mut zip, &root, name, None)?;
        }
    }
    crate::player::load(&root.join("libmpv-2.dll"))?;
    let _ = ROOT.set(root);
    Ok(())
}
