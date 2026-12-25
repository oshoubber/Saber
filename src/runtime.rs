//! A portable Saber.exe carries an appended ZIP. Only the two pinned engine
//! files and license texts are unpacked, never a path supplied by the archive.
#[cfg(feature = "portable")]
use lzma_rust2::XzReader;
use ring::digest::{Context, SHA256};
use std::{
    fs::{self, File},
    io::{self, Read},
    path::{Path, PathBuf},
    sync::OnceLock,
};
#[cfg(feature = "portable")]
use std::{io::BufReader, os::windows::fs::MetadataExt};
const MPV: &str = "0CDEA144D82472C0FA7B74E6184D30CBEA123D2BCAD9F4F8DEC9BDED4FCCB62A";
const FF: &str = "ED8F66CB877087A96F5BBB40A2944F0E764F2AD8870D5CB647360D912E62BC07";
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
#[cfg(feature = "portable")]
fn directory(path: &Path) -> io::Result<()> {
    fs::create_dir_all(path)?;
    if fs::symlink_metadata(path)?.file_attributes() & 0x400 != 0 {
        return Err(io::Error::other("Runtime folder is a link."));
    }
    Ok(())
}
// The XZ stream stores FFmpeg then libmpv. The fixed boundaries and hashes
// come from these specific upstream builds, never from the archive.
const ENGINES: [(&str, u64, &str); 2] = [
    ("ffmpeg.exe", 110_590_976, FF),
    ("libmpv-2.dll", 123_267_584, MPV),
];

#[cfg(feature = "portable")]
fn regular_file(path: &Path) -> io::Result<bool> {
    match fs::symlink_metadata(path) {
        Ok(meta) if meta.is_file() && meta.file_attributes() & 0x400 == 0 => Ok(true),
        Ok(_) => Err(io::Error::other("Unexpected runtime path.")),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(error) => Err(error),
    }
}

#[cfg(feature = "portable")]
fn install(
    input: &mut impl Read,
    dest: &Path,
    size: u64,
    expected: Option<&str>,
) -> io::Result<()> {
    let tmp = dest.with_extension(format!("{}.tmp", std::process::id()));
    let mut out = File::create_new(&tmp)?;
    let result = (|| {
        let n = io::copy(&mut input.take(size), &mut out)?;
        out.sync_all()?;
        drop(out);
        if n != size || expected.is_some_and(|s| checksum(&tmp).as_deref().ok() != Some(s)) {
            return Err(io::Error::other(
                "Damaged Saber runtime. Download Saber.exe again.",
            ));
        }
        fs::rename(&tmp, dest)
    })();
    if result.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    result
}
#[cfg(feature = "portable")]
fn unpack_engines(zip: &mut zip::ZipArchive<File>, root: &Path) -> io::Result<()> {
    let mut valid = [false; ENGINES.len()];
    for (i, (name, size, digest)) in ENGINES.iter().enumerate() {
        let dest = root.join(name);
        valid[i] =
            regular_file(&dest)? && dest.metadata()?.len() == *size && checksum(&dest)? == *digest;
    }
    if valid.iter().all(|v| *v) {
        return Ok(());
    }
    let entry = zip.by_name("engines.xz")?;
    if !entry.is_file() || entry.is_symlink() || entry.size() > 128 * 1024 * 1024 {
        return Err(io::Error::other("Invalid engine archive."));
    }
    let mut stream = XzReader::new_mem_limit(
        BufReader::with_capacity(256 * 1024, entry),
        false,
        160 * 1024,
    );
    for ((name, size, digest), cached) in ENGINES.into_iter().zip(valid) {
        if cached {
            // A second Saber process may already have the other engine open.
            io::copy(&mut stream.by_ref().take(size), &mut io::sink())?;
        } else {
            install(&mut stream, &root.join(name), size, Some(digest))?;
        }
    }
    if stream.read(&mut [0])? != 0 {
        return Err(io::Error::other("Unexpected trailing engine data."));
    }
    Ok(())
}

#[cfg(feature = "portable")]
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
        unpack_engines(&mut zip, &root)?;
        for name in [
            "notices.txt",
            "mpv-gpl.txt",
            "mpv-copyright.txt",
            "LICENSE",
            "README.txt",
            "SOURCE.txt",
        ] {
            let dest = root.join(name);
            regular_file(&dest)?;
            let mut entry = zip.by_name(name)?;
            let size = entry.size();
            if !entry.is_file() || entry.is_symlink() || size > 8 * 1024 * 1024 {
                return Err(io::Error::other("Invalid runtime notice."));
            }
            install(&mut entry, &dest, size, None)?;
        }
    }
    crate::player::load(&root.join("libmpv-2.dll"))?;
    let _ = ROOT.set(root);
    Ok(())
}

// MSIX installs and services these files alongside Saber, in a read-only directory.
#[cfg(not(feature = "portable"))]
pub fn initialize() -> io::Result<()> {
    let root = std::env::current_exe()?.with_file_name("media");
    for (name, size, digest) in ENGINES {
        let path = root.join(name);
        if fs::metadata(&path)?.len() != size || checksum(&path)? != digest {
            return Err(io::Error::other("Repair Saber from Windows Settings."));
        }
    }
    crate::player::load(&root.join("libmpv-2.dll"))?;
    let _ = ROOT.set(root);
    Ok(())
}

#[cfg(all(test, feature = "portable"))]
mod tests {
    use super::*;
    #[test]
    fn damaged_engine_never_replaces_an_existing_file() {
        let base = std::env::temp_dir().join(format!("saber-engine-{}", std::process::id()));
        fs::create_dir(&base).unwrap();
        let target = base.join("engine");
        fs::write(&target, b"original").unwrap();
        for data in [b"ab".as_slice(), b"bad"] {
            assert!(install(&mut &data[..], &target, 3, Some(FF)).is_err());
            assert_eq!(fs::read(&target).unwrap(), b"original");
            assert_eq!(fs::read_dir(&base).unwrap().count(), 1);
        }
        fs::remove_file(target).unwrap();
        fs::remove_dir(base).unwrap();
    }
}
