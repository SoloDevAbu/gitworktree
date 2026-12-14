use super::*;
use license::{atomic, hash, private, IO};
use std::io::{Read, Write};

const CHANGED: &str = "Files changed or became unavailable. Review again.";
const DAMAGED: &str = "Saved data is incomplete or damaged. Restore the private data backup.";
const LIMIT: u64 = 128 * 1024 * 1024;
#[derive(Serialize, Deserialize, Clone, PartialEq)]
pub struct Entry {
    pub hash: String,
    pub bytes: u64,
    pub executable: bool,
}
#[derive(Serialize, Deserialize, Clone, PartialEq)]
pub struct Snapshot {
    pub schema: u8,
    pub project: String,
    pub name: String,
    pub base: String,
    pub files: BTreeMap<String, Entry>,
    pub excluded: Vec<String>,
    pub deleted: Vec<String>,
}
#[derive(Serialize, Deserialize)]
pub struct Save {
    pub snapshot: Snapshot,
    pub label: String,
    pub time: u64,
    pub working: bool,
    pub pinned: bool,
}
pub type Contents = BTreeMap<String, Vec<u8>>;

pub fn safe(rel: &str) -> bool {
    !rel.is_empty()
        && rel.len() < 2048
        && !rel.contains(['\\', ':'])
        && !rel.chars().any(char::is_control)
        && rel.split('/').all(|s| {
            let v = s.to_lowercase();
            !s.is_empty()
                && !s.ends_with(['.', ' '])
                && !v.starts_with(".git/")
                && v != ".git"
                && !v.starts_with("git~")
                && !v.starts_with(".env")
                && !matches!(
                    v.split('.').next(),
                    Some("con" | "nul" | "aux" | "prn" | "com1" | "lpt1")
                )
                && storage::category(&v).is_none()
                && !matches!(
                    v.as_str(),
                    "id_rsa" | "id_ed25519" | ".npmrc" | ".netrc" | ".pypirc" | ".ssh" | ".aws"
                )
                && !["secret", "credential", ".pem", ".p12", ".pfx", ".key"]
                    .iter()
                    .any(|suffix| v.contains(suffix))
        })
}
pub fn bounded(p: &Path, max: u64) -> R<Vec<u8>> {
    let m = p.symlink_metadata().map_err(|_| CHANGED)?;
    if !m.is_file()
        || storage::link(&m)
        || m.len() > max
        || p.canonicalize().as_deref().ok() != Some(p)
    {
        return Err(CHANGED);
    }
    let mut data = Vec::new();
    fs::File::open(p)
        .and_then(|f| f.take(max + 1).read_to_end(&mut data))
        .map_err(|_| CHANGED)?;
    if data.len() as u64 != m.len() || p.canonicalize().as_deref().ok() != Some(p) {
        return Err(CHANGED);
    }
    Ok(data)
}
fn id_ok(v: &str) -> bool {
    v.len() == 64 && v.bytes().all(|b| b.is_ascii_hexdigit())
}
pub fn identity(p: &Path) -> R<String> {
    let (d, i, _) =
        storage::identity(p, &p.symlink_metadata().map_err(|_| CHANGED)?).ok_or(CHANGED)?;
    Ok(hash(format!("{d}/{i}").as_bytes()))
}
impl Workspace {
    pub fn capture(&self, id: &str, include: &[String]) -> R<(Snapshot, Contents)> {
        self.check_access()?;
        let root = self.validated(id)?;
        let common = metadata(&root, &self.prefs.roots)?;
        let base = git(&root, &["rev-parse", "--verify", "HEAD"])?;
        if !valid_oid(&base) {
            return Err("Commit a baseline first");
        }
        let mut s = Snapshot {
            schema: 1,
            project: identity(&common)?,
            name: display_name(&root),
            base,
            files: Default::default(),
            deleted: vec![],
            excluded: vec![],
        };
        let tracked = git(&root, &["ls-files", "--cached", "-z"])?;
        let other = git(&root, &["ls-files", "--others", "--exclude-standard", "-z"])?;
        let ignored = git(
            &root,
            &[
                "ls-files",
                "--cached",
                "--ignored",
                "--exclude-standard",
                "-z",
            ],
        )?;
        let ignored: BTreeSet<_> = ignored.split_terminator('\0').collect();
        let mut paths = BTreeSet::new();
        let mut contents = BTreeMap::new();
        let mut total = 0;
        for (items, untracked) in [(tracked, false), (other, true)] {
            for rel in items.split_terminator('\0') {
                self.check_access()?;
                if !paths.insert(rel.to_lowercase()) || paths.len() > 10000 {
                    return Err("Case collision, unresolved index or more than 10,000 files");
                }
                if !safe(rel)
                    || ignored.contains(rel)
                    || (untracked && !include.iter().any(|v| v == rel))
                {
                    s.excluded.push(rel.into());
                    continue;
                }
                let p = root.join(rel);
                let m = match p.symlink_metadata() {
                    Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                        s.deleted.push(rel.into());
                        continue;
                    }
                    Err(_) => return Err(CHANGED),
                    Ok(m) => m,
                };
                if !m.is_file()
                    || storage::link(&m)
                    || m.len() > 16 * 1024 * 1024
                    || p.canonicalize().as_deref().ok() != Some(&p)
                    || storage::identity(&p, &m).is_none_or(|v| v.2 != 1)
                {
                    s.excluded.push(rel.into());
                    continue;
                }
                total += m.len();
                if total > LIMIT {
                    return Err("Capture exceeds 128 MiB. Protection paused.");
                }
                let bytes = bounded(&p, m.len())?;
                let digest = hash(&bytes);
                #[cfg(unix)]
                let executable = {
                    use std::os::unix::fs::PermissionsExt;
                    m.permissions().mode() & 0o111 != 0
                };
                #[cfg(windows)]
                let executable = false;
                contents.insert(digest.clone(), bytes);
                s.files.insert(
                    rel.into(),
                    Entry {
                        hash: digest,
                        bytes: m.len(),
                        executable,
                    },
                );
            }
        }
        for rel in git(
            &root,
            &[
                "diff",
                "--cached",
                "--no-renames",
                "--name-only",
                "--diff-filter=D",
                "-z",
                "HEAD",
                "--",
            ],
        )?
        .split_terminator('\0')
        {
            if safe(rel) && !s.files.contains_key(rel) {
                s.deleted.push(rel.into())
            }
        }
        if self.validated(id)? != root
            || identity(&common)? != s.project
            || git(&root, &["rev-parse", "HEAD"])? != s.base
        {
            return Err(CHANGED);
        }
        Ok((s, contents))
    }
}
pub fn digest(s: &Snapshot) -> R<String> {
    Ok(hash(&serde_json::to_vec(s).map_err(|_| IO)?))
}
pub struct Vault {
    dir: PathBuf,
    _lock: fs::File,
}
impl Vault {
    pub fn open(dir: &Path) -> R<Self> {
        let dir = private(&dir.join("versions-v1"))?;
        let file = dir.join("vault.lock");
        if file.symlink_metadata().is_ok_and(|m| storage::link(&m)) {
            return Err(IO);
        }
        let lock = fs::File::options()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(file)
            .map_err(|_| IO)?;
        lock.try_lock()
            .map_err(|_| "Saved versions are busy. Retry.")?;
        Ok(Self { dir, _lock: lock })
    }
    fn path(&self, key: &str) -> R<PathBuf> {
        if !id_ok(key) {
            return Err(DAMAGED);
        }
        Ok(self.dir.join(format!("{key}.json")))
    }
    pub fn load(&self, key: &str) -> R<Save> {
        let save: Save = serde_json::from_slice(&bounded(&self.path(key)?, 16 * 1024 * 1024)?)
            .map_err(|_| DAMAGED)?;
        let s = &save.snapshot;
        if s.schema != 1
            || s.files.keys().any(|p| !safe(p))
            || s.deleted.iter().any(|p| !safe(p))
            || self.key(&save)? != key
        {
            return Err(DAMAGED);
        }
        Ok(save)
    }
    fn key(&self, s: &Save) -> R<String> {
        Ok(hash(
            format!("{}:{}:{}", digest(&s.snapshot)?, s.time, s.label).as_bytes(),
        ))
    }
    fn list(&self) -> R<Vec<(String, Save)>> {
        let mut saves = vec![];
        for item in fs::read_dir(&self.dir).map_err(|_| IO)? {
            let file = item.map_err(|_| IO)?.path();
            if file.extension().is_some_and(|v| v == "json") {
                let key = file.file_stem().and_then(|v| v.to_str()).ok_or(DAMAGED)?;
                saves.push((key.to_owned(), self.load(key)?));
            }
        }
        saves.sort_by_key(|(_, s)| std::cmp::Reverse(s.time));
        Ok(saves)
    }
    pub fn timeline(&self) -> R<Value> {
        Ok(Value::Array(self.list()?.into_iter().map(|(key,s)|json!({"key":key,"time":s.time,"label":s.label,"name":s.snapshot.name,"base":s.snapshot.base,"project":s.snapshot.project,"working":s.working,"pinned":s.pinned,"count":s.snapshot.files.len(),"excluded":s.snapshot.excluded.len()})).collect()))
    }
    pub fn blobs(&self, s: &Snapshot) -> R<Contents> {
        let mut out = Contents::new();
        let mut total = 0;
        for e in s.files.values() {
            total += e.bytes.min(LIMIT + 1);
            if total > LIMIT || !id_ok(&e.hash) {
                return Err(DAMAGED);
            }
            let bytes = bounded(&self.dir.join(&e.hash), e.bytes).map_err(|_| DAMAGED)?;
            if bytes.len() as u64 != e.bytes || hash(&bytes) != e.hash {
                return Err(DAMAGED);
            }
            out.insert(e.hash.clone(), bytes);
        }
        Ok(out)
    }
    fn write(&self, key: &str, s: &Save) -> R<()> {
        atomic(&self.path(key)?, &serde_json::to_vec(s).map_err(|_| IO)?)
    }
    pub fn publish(
        &self,
        snapshot: Snapshot,
        contents: &Contents,
        label: String,
        limit: u64,
    ) -> R<String> {
        if label.len() > 160 {
            return Err("Shorten the label");
        }
        let mut used = 0;
        for item in fs::read_dir(&self.dir).map_err(|_| IO)? {
            used += item.map_err(|_| IO)?.metadata().map_err(|_| IO)?.len()
        }
        let save = Save {
            snapshot,
            time: now(),
            working: false,
            pinned: false,
            label,
        };
        let key = self.key(&save)?;
        if self.path(&key)?.try_exists().map_err(|_| IO)? {
            self.load(&key)?;
            return Ok(key);
        }
        let needed = contents
            .iter()
            .filter(|(k, _)| !self.dir.join(k).exists())
            .map(|(_, b)| b.len() as u64)
            .sum::<u64>()
            + serde_json::to_vec(&save).map_err(|_| IO)?.len() as u64;
        if used + needed > limit.clamp(64, 4096) * 1024 * 1024 {
            return Err("Storage limit reached. Protection paused. No versions removed.");
        }
        for (k, b) in contents {
            if hash(b) != *k {
                return Err(DAMAGED);
            }
            let path = self.dir.join(k);
            if !path.try_exists().map_err(|_| IO)? {
                atomic(&path, b)?
            }
        }
        self.blobs(&save.snapshot)?;
        self.write(&key, &save)?;
        Ok(key)
    }
    pub fn mark(&self, w: &Workspace, key: &str, action: &str) -> R<Value> {
        let mut save = self.load(key)?;
        match action {
            "working" => save.working = !save.working,
            "pin" => save.pinned = !save.pinned,
            "remove" if !save.pinned => {
                let shared: BTreeSet<_> = self
                    .list()?
                    .into_iter()
                    .filter(|(id, _)| id != key)
                    .flat_map(|(_, s)| s.snapshot.files.into_values().map(|e| e.hash))
                    .collect();
                let blobs = self.blobs(&save.snapshot)?;
                let size = blobs
                    .iter()
                    .filter(|(k, _)| !shared.contains(*k))
                    .map(|(_, v)| v.len())
                    .sum::<usize>();
                actions::approve(&format!("Delete saved copy {} · {} · {}? {} files, {} exclusive bytes. Shared files and original project retained.",save.snapshot.name,save.label,key,save.snapshot.files.len(),size))?;
                w.check_access()?;
                if self.load(key)?.pinned {
                    return Err(CHANGED);
                }
                fs::remove_file(self.path(key)?).map_err(|_| IO)?;
                for k in blobs.keys().filter(|k| !shared.contains(*k)) {
                    let p = self.dir.join(k);
                    if hash(&bounded(&p, LIMIT)?) != *k {
                        return Err(CHANGED);
                    }
                    fs::remove_file(p).map_err(|_| IO)?
                }
                return Ok(Value::Null);
            }
            _ => return Err("Unpin the version first"),
        }
        self.write(key, &save)?;
        Ok(Value::Null)
    }
}
pub fn combine(current: &mut Snapshot, saved: &Snapshot, selected: &[String]) -> R<()> {
    if current.project != saved.project || selected.is_empty() {
        return Err("Choose files from the same project");
    }
    for p in selected {
        if !safe(p) {
            return Err(DAMAGED);
        }
        if let Some(e) = saved.files.get(p) {
            current.files.insert(p.clone(), e.clone());
        } else if saved.deleted.contains(p) {
            current.files.remove(p);
        } else {
            return Err(CHANGED);
        }
    }
    Ok(())
}
pub fn write_copy(root: &Path, grant: &Grant, s: &Snapshot, contents: &Contents) -> R<()> {
    if !grant.valid(root) || fs::read_dir(root).map_err(|_| IO)?.next().is_some() {
        return Err("Choose an empty local folder");
    }
    for (rel, e) in &s.files {
        if !safe(rel) || !grant.valid(root) {
            return Err(CHANGED);
        }
        let bytes = contents.get(&e.hash).ok_or(DAMAGED)?;
        if hash(bytes) != e.hash {
            return Err(DAMAGED);
        }
        let mut p = root.to_owned();
        let mut parts = rel.split('/').peekable();
        while let Some(part) = parts.next() {
            p.push(part);
            if parts.peek().is_some() {
                if let Err(error) = fs::create_dir(&p) {
                    if error.kind() != std::io::ErrorKind::AlreadyExists {
                        return Err(IO);
                    }
                }
                if p.canonicalize().as_ref().ok() != Some(&p)
                    || storage::link(&p.symlink_metadata().map_err(|_| IO)?)
                {
                    return Err(CHANGED);
                }
            }
        }
        if p.parent().and_then(|v| v.canonicalize().ok()).as_deref() != p.parent() {
            return Err(CHANGED);
        }
        let mut f = fs::File::create_new(&p).map_err(|_| {
            "Copy interrupted. Inspect partial files and retry in a new empty folder."
        })?;
        f.write_all(bytes)
            .and_then(|_| f.sync_all())
            .map_err(|_| IO)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            f.set_permissions(fs::Permissions::from_mode(if e.executable {
                0o700
            } else {
                0o600
            }))
            .map_err(|_| IO)?;
        }
    }
    Ok(())
}
pub fn destination(s: &Snapshot) -> R<(PathBuf, Grant)> {
    let dest = pick("Choose an empty local folder for the copy")
        .ok_or("Cancelled")?
        .canonicalize()
        .map_err(|_| IO)?;
    let grant = Grant::new(&dest, Scope::Folders)?;
    if fs::read_dir(&dest).map_err(|_| IO)?.next().is_some() {
        return Err("Choose an empty folder");
    }
    actions::approve(&format!("Write {} captured files to {}? {} exclusions. No Git metadata or staging. Existing files will never be replaced.",s.files.len(),pretty(&dest),s.excluded.len()))?;
    Ok((dest, grant))
}
