use super::*;
use ed25519_dalek::{Signature, VerifyingKey};
use sha2::{Digest, Sha256};
use std::io::Write;

const WEEK: u64 = 7 * 86400;
pub const LOCKED: &str = "Access required";
pub const IO: &str = "Private storage unavailable. Check permissions and free space.";
pub fn hash(bytes: &[u8]) -> String {
    use std::fmt::Write;
    let mut out = String::with_capacity(64);
    for b in Sha256::digest(bytes) {
        let _ = write!(out, "{b:02x}");
    }
    out
}

pub fn private(dir: &Path) -> R<PathBuf> {
    let mut builder = fs::DirBuilder::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        builder.mode(0o700);
    }
    builder.recursive(true).create(dir).map_err(|_| IO)?;
    let meta = dir.symlink_metadata().map_err(|_| IO)?;
    if storage::link(&meta) || !meta.is_dir() {
        return Err(IO);
    }
    dir.canonicalize().map_err(|_| IO)
}
pub fn atomic(file: &Path, bytes: &[u8]) -> R<()> {
    let mut tmp = tempfile::NamedTempFile::new_in(file.parent().ok_or(IO)?).map_err(|_| IO)?;
    tmp.write_all(bytes)
        .and_then(|_| tmp.as_file().sync_all())
        .map_err(|_| IO)?;
    tmp.persist(file).map_err(|_| IO)?;
    Ok(())
}
fn decode<const N: usize>(s: &str) -> Option<[u8; N]> {
    if !s.is_ascii() || s.len() != N * 2 {
        return None;
    }
    let mut out = [0; N];
    for (i, b) in out.iter_mut().enumerate() {
        *b = u8::from_str_radix(&s[i * 2..i * 2 + 2], 16).ok()?;
    }
    Some(out)
}
// Each build contains only the public verification ring. Keep old IDs on rotation.
fn verify(key: &str, ring: &str) -> Option<String> {
    if key.len() > 256 {
        return None;
    }
    let (payload, sig) = key.rsplit_once('.')?;
    let parts: Vec<_> = payload.split('.').collect();
    let ["WT1", "worktree", "lifetime", kid, id] = parts[..] else {
        return None;
    };
    decode::<16>(id)?;
    if kid.is_empty() || !kid.bytes().all(|b| b.is_ascii_alphanumeric()) {
        return None;
    }
    let public = ring
        .split(',')
        .filter_map(|v| v.split_once('='))
        .find(|(k, _)| *k == kid)?
        .1;
    let vk = VerifyingKey::from_bytes(&decode(public)?).ok()?;
    vk.verify_strict(payload.as_bytes(), &Signature::from_bytes(&decode(sig)?))
        .ok()?;
    Some(id[24..].to_owned())
}
#[derive(Serialize, Deserialize)]
struct Trial {
    start: u64,
    end: u64,
    last: u64,
    checksum: String,
}
impl Trial {
    fn digest(&self) -> String {
        hash(format!("{}:{}:{}", self.start, self.end, self.last).as_bytes())
    }
}
#[derive(Debug, Serialize, PartialEq)]
#[serde(tag = "state", rename_all = "camelCase")]
pub enum Access {
    Welcome,
    Trial { end: u64, observed: u64 },
    Expired,
    Clock,
    Corrupt,
    Lifetime { reference: String },
}
impl Access {
    pub fn deadline(&self) -> Option<u64> {
        match self {
            Self::Trial { end, .. } => Some(*end),
            Self::Lifetime { .. } => Some(u64::MAX),
            _ => None,
        }
    }
}
fn read(p: &Path) -> R<Option<Vec<u8>>> {
    match p.symlink_metadata() {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Ok(m) if m.is_file() && !storage::link(&m) && m.len() <= 4096 => {
            fs::read(p).map(Some).map_err(|_| IO)
        }
        _ => Err(IO),
    }
}
pub fn access(dir: &Path, op: &Request, time: u64) -> R<Access> {
    resolve(
        dir,
        op,
        time,
        option_env!("WORKTREE_PUBLIC_KEYS").unwrap_or(""),
    )
}
fn resolve(dir: &Path, op: &Request, time: u64, ring: &str) -> R<Access> {
    let dir = private(dir)?;
    let file = dir.join("access.lock");
    if file.symlink_metadata().is_ok_and(|m| storage::link(&m)) {
        return Err(IO);
    }
    let lock = fs::File::options()
        .write(true)
        .read(true)
        .create(true)
        .truncate(false)
        .open(file)
        .map_err(|_| IO)?;
    lock.lock().map_err(|_| IO)?;
    let license = dir.join("license-v1");
    if let Request::Activate { key } = op {
        let reference = verify(key.trim(), ring)
            .ok_or("Invalid Worktree key. Check the entire key and try again.")?;
        atomic(&license, key.trim().as_bytes())?;
        return Ok(Access::Lifetime { reference });
    }
    if let Some(key) = read(&license)? {
        return Ok(std::str::from_utf8(&key)
            .ok()
            .and_then(|s| verify(s, ring))
            .map_or(Access::Corrupt, |reference| Access::Lifetime { reference }));
    }
    let path = dir.join("trial-v1.json");
    let mut trial = match read(&path)? {
        Some(bytes) => match serde_json::from_slice::<Trial>(&bytes) {
            Ok(v)
                if v.start > 0
                    && v.start.checked_add(WEEK) == Some(v.end)
                    && v.last >= v.start
                    && v.checksum == v.digest() =>
            {
                v
            }
            _ => return Ok(Access::Corrupt),
        },
        None if matches!(op, Request::StartTrial) && time > 0 => Trial {
            start: time,
            end: time.checked_add(WEEK).ok_or(IO)?,
            last: 0,
            checksum: String::new(),
        },
        None => return Ok(Access::Welcome),
    };
    if trial.last >= trial.end {
        return Ok(Access::Expired);
    }
    if time.saturating_add(300) < trial.last {
        return Ok(Access::Clock);
    }
    if time > trial.last {
        trial.last = time;
        trial.checksum = trial.digest();
        atomic(&path, &serde_json::to_vec(&trial).map_err(|_| IO)?)?;
    }
    Ok(if time >= trial.end {
        Access::Expired
    } else {
        Access::Trial {
            end: trial.end,
            observed: trial.last,
        }
    })
}
#[cfg(test)]
mod tests {
    use super::*;
    use ed25519_dalek::{Signer, SigningKey};
    #[test]
    fn concurrent_start_rollback_restart_and_expiry() {
        let t = tempfile::tempdir().unwrap();
        let p = t.path();
        let status = |n| resolve(p, &Request::Access, n, "").unwrap();
        assert_eq!(status(999), Access::Welcome);
        std::thread::scope(|s| {
            for _ in 0..5 {
                s.spawn(|| {
                    assert_eq!(
                        resolve(p, &Request::StartTrial, 1000, "")
                            .unwrap()
                            .deadline(),
                        Some(1000 + WEEK)
                    )
                });
            }
        });
        assert_eq!(status(500), Access::Clock);
        assert_eq!(status(990).deadline(), Some(1000 + WEEK));
        assert_eq!(
            resolve(p, &Request::StartTrial, 999 + WEEK, "")
                .unwrap()
                .deadline(),
            Some(1000 + WEEK)
        );
        assert_eq!(status(1000 + WEEK), Access::Expired);
        assert_eq!(status(1000), Access::Expired);
        assert_eq!(
            resolve(p, &Request::Refresh, 1000, "").unwrap().deadline(),
            None
        );
    }
    #[test]
    fn offline_activation_survives_corruption_and_bad_entry() {
        let t = tempfile::tempdir().unwrap();
        let p = t.path();
        let sk = SigningKey::from_bytes(&[7; 32]);
        let ring = format!(
            "test={}",
            sk.verifying_key()
                .to_bytes()
                .iter()
                .map(|b| format!("{b:02x}"))
                .collect::<String>()
        );
        let payload = "WT1.worktree.lifetime.test.0123456789abcdef0123456789abcdef";
        let key = format!("{payload}.{}", sk.sign(payload.as_bytes()));
        resolve(p, &Request::StartTrial, 10, &ring).unwrap();
        fs::write(p.join("trial-v1.json"), "broken").unwrap();
        assert_eq!(
            resolve(p, &Request::StartTrial, 11, &ring),
            Ok(Access::Corrupt)
        );
        assert_eq!(
            resolve(p, &Request::Activate { key }, 11, &ring)
                .unwrap()
                .deadline(),
            Some(u64::MAX)
        );
        assert!(resolve(p, &Request::Activate { key: "bad".into() }, 0, &ring).is_err());
        assert_eq!(
            resolve(p, &Request::Refresh, 0, &ring).unwrap().deadline(),
            Some(u64::MAX)
        );
    }
}
