use super::*;
use std::collections::HashSet;
#[cfg(windows)]
pub fn same_volume(_: &Path, _: &fs::Metadata) -> bool {
    true
}
#[cfg(not(windows))]
pub fn same_volume(p: &Path, m: &fs::Metadata) -> bool {
    use std::os::unix::fs::MetadataExt;
    p.metadata().is_ok_and(|parent| parent.dev() == m.dev())
}
pub fn link(m: &fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        m.file_attributes() & 1024 != 0
    }
    #[cfg(not(windows))]
    {
        m.is_symlink()
    }
}
#[cfg(windows)]
pub fn identity(p: &Path, _: &fs::Metadata) -> Option<(u64, u64, u64)> {
    use std::os::windows::{fs::OpenOptionsExt, io::AsRawHandle};
    use windows_sys::Win32::Storage::FileSystem::{
        GetFileInformationByHandle, BY_HANDLE_FILE_INFORMATION,
    };
    let f = fs::OpenOptions::new()
        .access_mode(128)
        .custom_flags(0x02200000)
        .open(p)
        .ok()?;
    let mut i = BY_HANDLE_FILE_INFORMATION::default();
    // The file handle remains open and i is writable for the entire call.
    if unsafe { GetFileInformationByHandle(f.as_raw_handle(), &mut i) } == 0 {
        return None;
    }
    Some((
        i.dwVolumeSerialNumber.into(),
        (u64::from(i.nFileIndexHigh) << 32) | u64::from(i.nFileIndexLow),
        i.nNumberOfLinks.into(),
    ))
}
#[cfg(not(windows))]
pub fn identity(_: &Path, m: &fs::Metadata) -> Option<(u64, u64, u64)> {
    use std::os::unix::fs::MetadataExt;
    Some((m.dev(), m.ino(), m.nlink()))
}
pub fn category(name: &str) -> Option<&'static str> {
    match name {
        "node_modules" | "vendor" => Some("Dependencies"),
        ".next" | "dist" | "build" | "out" | "target" => Some("Build outputs"),
        ".cache" | ".turbo" | ".parcel-cache" => Some("Caches"),
        _ => None,
    }
}
fn summarize(name: &str, size: u64, mut children: Vec<Value>) -> Value {
    children.sort_unstable_by_key(|v| std::cmp::Reverse(v["size"].as_u64()));
    children.truncate(100);
    let rest = size
        - children
            .iter()
            .filter_map(|t| t["size"].as_u64())
            .sum::<u64>();
    if rest > 0 {
        children.push(json!({"name":"Other files","size":rest}))
    }
    json!({"name":name,"size":size,"children":children})
}
#[derive(Default)]
pub struct Scan {
    pub root: Option<PathBuf>,
    pub tracked: HashSet<PathBuf>,
    pub targets: BTreeMap<String, PathBuf>,
    pub keys: std::collections::hash_map::RandomState,
    pub stop: Arc<AtomicBool>,
    pub seen: HashSet<(u64, u64)>,
    pub errors: u64,
    pub count: u64,
    pub shared: u64,
    pub links: u64,
    pub fingerprint: u64,
    pub newest: u64,
    pub nested: bool,
}
impl Scan {
    pub fn measure(&mut self, p: &Path, progress: &impl Fn(u64)) -> R<Value> {
        self.root = Some(p.to_owned());
        self.tracked = match git(p, &["ls-files", "--cached", "-z"]) {
            Ok(v) => v.split_terminator('\0').map(|rel| p.join(rel)).collect(),
            Err(_) => {
                self.errors += 1;
                HashSet::new()
            }
        };
        let result = self.walk(p, true, 0, progress);
        self.root = None;
        result
    }
    pub fn walk(
        &mut self,
        p: &Path,
        skip_git: bool,
        depth: usize,
        progress: &impl Fn(u64),
    ) -> R<Value> {
        if self.stop.load(Ordering::Relaxed) {
            return Err("Scan cancelled");
        }
        if depth > 128 {
            return Err("Directory depth limit");
        }
        if p.canonicalize().as_deref().ok() != Some(p) {
            return Err("Directory changed");
        }
        if depth > 0
            && skip_git
            && (p.join(".git").symlink_metadata().is_ok()
                || (p.join("HEAD").is_file() && p.join("objects").is_dir()))
        {
            self.nested = true;
            return Ok(json!({"name":"Separate repository","size":0}));
        }
        let mut classes: BTreeMap<&str, (u64, Vec<Value>)> = BTreeMap::new();
        let categorize = self
            .root
            .as_ref()
            .and_then(|root| p.strip_prefix(root).ok())
            .is_some_and(|rel| !rel.iter().any(|c| category(&c.to_string_lossy()).is_some()));
        let mut bytes = 0;
        let mut children = vec![];
        for item in fs::read_dir(p).map_err(|_| "Directory unavailable")? {
            if self.stop.load(Ordering::Relaxed) {
                return Err("Scan cancelled");
            }
            self.count += 1;
            if self.count.is_multiple_of(500) {
                progress(self.count)
            }
            let Ok(entry) = item else {
                self.errors += 1;
                continue;
            };
            let path = entry.path();
            if skip_git && entry.file_name() == ".git" {
                continue;
            }
            let Ok(m) = path.symlink_metadata() else {
                self.errors += 1;
                continue;
            };
            if link(&m) || !same_volume(p, &m) {
                self.links += 1;
                continue;
            }
            if let Ok(t) = m
                .modified()
                .and_then(|v| v.duration_since(UNIX_EPOCH).map_err(std::io::Error::other))
            {
                use std::hash::{Hash, Hasher};
                let mut hash = std::hash::DefaultHasher::new();
                (entry.file_name(), m.len(), t).hash(&mut hash);
                self.fingerprint ^= hash.finish();
                self.newest = self.newest.max(t.as_secs())
            } else {
                self.errors += 1;
            }
            let mut child = if m.is_dir() {
                match self.walk(&path, skip_git, depth + 1, progress) {
                    Ok(v) => v,
                    Err("Scan cancelled") => return Err("Scan cancelled"),
                    Err(_) => {
                        self.errors += 1;
                        continue;
                    }
                }
            } else if m.is_file() {
                let Some((a, b, n)) = identity(&path, &m) else {
                    self.errors += 1;
                    continue;
                };
                if !self.seen.insert((a, b)) {
                    continue;
                }
                if n > 1 {
                    self.shared += m.len();
                    continue;
                }
                json!({"name":entry.file_name().to_string_lossy(),"size":m.len()})
            } else {
                continue;
            };
            let size = child["size"].as_u64().unwrap_or(0);
            bytes += size;
            if categorize && size > 0 {
                let name = entry.file_name().to_string_lossy().into_owned();
                if m.is_dir() {
                    if let Some(kind) = category(&name) {
                        use std::hash::BuildHasher;
                        let token = format!("{:016x}", self.keys.hash_one(&path));
                        self.targets.insert(token.clone(), path.clone());
                        child["target"] = json!(token);
                        let (n, items) = classes.entry(kind).or_default();
                        *n += size;
                        items.push(child.clone())
                    } else if let Some(parts) = child["categories"].take().as_array_mut() {
                        for mut part in parts.drain(..) {
                            let key = match part["name"].as_str() {
                                Some("Source & assets") => "Source & assets",
                                Some("Build outputs") => "Build outputs",
                                Some("Dependencies") => "Dependencies",
                                Some("Caches") => "Caches",
                                _ => "Other files",
                            };
                            let (n, items) = classes.entry(key).or_default();
                            *n += part["size"].as_u64().unwrap_or(0);
                            part["name"] = json!(name);
                            items.push(part);
                        }
                    }
                } else {
                    let kind = if self.tracked.contains(&path) {
                        "Source & assets"
                    } else {
                        "Other files"
                    };
                    let (n, items) = classes.entry(kind).or_default();
                    *n += size;
                    items.push(child.clone());
                }
            }
            if m.is_dir() || m.len() >= 1024 * 1024 {
                children.push(child)
            }
        }
        let mut result = summarize(
            &p.file_name().unwrap_or_default().to_string_lossy(),
            bytes,
            children,
        );
        if categorize {
            result["categories"] = json!(classes
                .into_iter()
                .map(|(name, (n, items))| summarize(name, n, items))
                .collect::<Vec<_>>())
        }
        Ok(result)
    }
}
