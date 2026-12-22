use ring::digest::{Context, SHA256};
use ring::signature::{ED25519, UnparsedPublicKey};
use serde::Deserialize;
use std::{
    fs::File,
    io::{self, Read},
    path::Path,
};

pub const CURRENT: &str = env!("CARGO_PKG_VERSION");
pub const KEY: &[u8; 32] = include_bytes!("../../assets/update.pub");
pub const ASSET: &str = "Saber.exe";
const LIMIT: u64 = 512 * 1024 * 1024;
fn version(text: &str) -> Option<[u32; 3]> {
    let mut parts = text.split('.');
    let mut out = [0; 3];
    for slot in &mut out {
        let s = parts.next()?;
        if !s.bytes().all(|b| b.is_ascii_digit()) || (s.len() > 1 && s.starts_with('0')) {
            return None;
        }
        *slot = s.parse().ok()?;
    }
    parts.next().is_none().then_some(out)
}
pub fn newer(v: &str) -> bool {
    version(v)
        .zip(version(CURRENT))
        .is_some_and(|(next, installed)| next > installed)
}
#[derive(Deserialize)]
struct Release {
    draft: bool,
    prerelease: bool,
    tag_name: String,
    assets: Vec<Asset>,
}
#[derive(Deserialize)]
struct Asset {
    id: u64,
    name: String,
    state: String,
}
pub fn asset_id(bytes: &[u8], version: &str, name: &str) -> io::Result<u64> {
    if discover(bytes)?.as_deref() != Some(version) {
        return Err(io::Error::other("Release changed. Check again."));
    }
    let release: Release = serde_json::from_slice(bytes)?;
    release
        .assets
        .into_iter()
        .find(|a| a.name == name && a.state == "uploaded" && a.id != 0)
        .map(|a| a.id)
        .ok_or_else(|| io::Error::other("Missing release asset."))
}
pub fn discover(bytes: &[u8]) -> io::Result<Option<String>> {
    let r: Release = serde_json::from_slice(bytes)?;
    let Some(v) = r.tag_name.strip_prefix('v') else {
        return Ok(None);
    };
    if r.draft || r.prerelease || !newer(v) {
        return Ok(None);
    }
    for name in [ASSET, "update.json", "update.json.sig"] {
        if r.assets
            .iter()
            .filter(|a| a.name == name && a.state == "uploaded")
            .count()
            != 1
        {
            return Err(io::Error::other(
                "This release is missing signed update files.",
            ));
        }
    }
    Ok(Some(v.to_string()))
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Manifest {
    app: String,
    pub version: String,
    target: String,
    distribution: String,
    asset: String,
    pub size: u64,
    sha256: String,
}
pub fn signed(
    data: &[u8],
    signature: &[u8],
    release: &str,
    key: &[u8; 32],
) -> io::Result<Manifest> {
    if data.len() > 8192
        || signature.len() != 64
        || UnparsedPublicKey::new(&ED25519, key)
            .verify(data, signature)
            .is_err()
    {
        return Err(io::Error::other(
            "Saber could not verify the release signature.",
        ));
    }
    let m: Manifest = serde_json::from_slice(data)?;
    if m.app != "oshoubber/Saber"
        || m.version != release
        || !newer(&m.version)
        || m.target != "x86_64-pc-windows-msvc"
        || m.distribution != "portable-exe"
        || m.asset != ASSET
        || !(1..=LIMIT).contains(&m.size)
        || m.sha256.len() != 64
        || !m.sha256.bytes().all(|b| b.is_ascii_hexdigit())
    {
        return Err(io::Error::other(
            "The signed release does not match this installation.",
        ));
    }
    Ok(m)
}
/// Reject an incompatible payload while the original window is still open.
pub(super) fn windows_x64(path: &Path) -> io::Result<()> {
    use std::io::{Seek, SeekFrom};
    let mut file = File::open(path)?;
    let invalid = || io::Error::other("This download is not a Windows x64 executable.");
    let mut dos = [0u8; 64];
    if file.read_exact(&mut dos).is_err() || &dos[..2] != b"MZ" {
        return Err(invalid());
    }
    let offset = u32::from_le_bytes(dos[60..64].try_into().unwrap());
    file.seek(SeekFrom::Start(offset as u64))?;
    let mut pe = [0u8; 26];
    if file.read_exact(&mut pe).is_err()
        || &pe[..6] != b"PE\0\0\x64\x86"
        || &pe[24..] != b"\x0b\x02"
    {
        return Err(invalid());
    }
    Ok(())
}
#[test]
fn reject_invalid_windows_image_before_handoff() {
    assert!(windows_x64(&std::env::current_exe().unwrap()).is_ok());
    assert!(windows_x64(Path::new("Cargo.toml")).is_err());
}

pub(super) fn hash(path: &Path) -> io::Result<Vec<u8>> {
    let mut digest = Context::new(&SHA256);
    let mut file = File::open(path)?;
    let mut buffer = [0; 32768];
    loop {
        let n = file.read(&mut buffer)?;
        if n == 0 {
            break;
        }
        digest.update(&buffer[..n]);
    }
    Ok(digest.finish().as_ref().to_vec())
}
impl Manifest {
    pub fn check(&self, path: &Path) -> io::Result<()> {
        if path.metadata()?.len() != self.size
            || !hash(path)?
                .iter()
                .map(|b| format!("{b:02x}"))
                .collect::<String>()
                .eq_ignore_ascii_case(&self.sha256)
        {
            return Err(io::Error::other(
                "The download is incomplete or its checksum is wrong.",
            ));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ring::signature::{Ed25519KeyPair, KeyPair};
    #[test]
    fn stable_numeric_only() {
        for v in [
            "0.0.0",
            CURRENT,
            "0.01.1",
            "4.0.1-beta",
            "v6.0.0",
            "2.0",
            "6.0.4.5",
            "+1.0.0",
        ] {
            assert!(version(v) <= version(CURRENT));
        }
        assert!(version("1.10.0") > version("1.9.99"));
        for (draft, pre) in [(true, false), (false, true)] {
            let release = serde_json::json!({"draft":draft,"prerelease":pre,"tag_name":"v400.0.0","assets":[]});
            assert_eq!(discover(release.to_string().as_bytes()).unwrap(), None);
        }
    }
    #[test]
    fn signature_identity_and_payload_are_independent_checks() {
        let key = Ed25519KeyPair::from_seed_unchecked(&[42; 32]).unwrap();
        let pk = key.public_key().as_ref().try_into().unwrap();
        let v = "500.0.0";
        let m = serde_json::json!({"app":"oshoubber/Saber","version":v,"target":"x86_64-pc-windows-msvc","distribution":"portable-exe","asset":ASSET,"size":3,"sha256":"ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"});
        let bytes = serde_json::to_vec(&m).unwrap();
        let sig = key.sign(&bytes);
        let ok = signed(&bytes, sig.as_ref(), v, pk).unwrap();
        assert!(signed(&bytes, sig.as_ref(), v, KEY).is_err());
        assert!(signed(&bytes, &[0; 64], v, pk).is_err());
        assert!(signed(&bytes, sig.as_ref(), "499.0.0", pk).is_err());
        for field in ["app", "target", "distribution", "asset", "version"] {
            let mut bad = m.clone();
            bad[field] = "other".into();
            let b = serde_json::to_vec(&bad).unwrap();
            assert!(signed(&b, key.sign(&b).as_ref(), v, pk).is_err());
        }
        let p = std::env::temp_dir().join(format!("saber-payload-{}", std::process::id()));
        for b in [b"ab".as_slice(), b"axc", b"abcd", b"abc"] {
            std::fs::write(&p, b).unwrap();
            assert_eq!(ok.check(&p).is_ok(), b == b"abc");
        }
        std::fs::remove_file(p).unwrap();
    }
}
#[test]
fn latest_release_requires_exact_uploaded_assets() {
    let mut release =
        serde_json::json!({"draft":false,"prerelease":false,"tag_name":"v800.1.2","assets":[]});
    assert!(discover(&serde_json::to_vec(&release).unwrap()).is_err());
    for name in [ASSET, "update.json", "update.json.sig"] {
        release["assets"]
            .as_array_mut()
            .unwrap()
            .push(serde_json::json!({"id":1,"name":name,"state":"uploaded"}));
    }
    assert_eq!(
        discover(&serde_json::to_vec(&release).unwrap())
            .unwrap()
            .as_deref(),
        Some("800.1.2")
    );
    for version in ["v0.0.0", "v99.0.1-alpha", "v99.0.0/other", "junk"] {
        release["tag_name"] = version.into();
        assert!(
            discover(&serde_json::to_vec(&release).unwrap())
                .unwrap()
                .is_none()
        );
    }
    release["tag_name"] = "v800.1.2".into();
    release["assets"][0]["state"] = "starter".into();
    assert!(discover(&serde_json::to_vec(&release).unwrap()).is_err());
}
