use super::*;

#[derive(Deserialize, Serialize, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum Scope {
    Home,
    Profile,
    Users,
    Computer,
    Folders,
}

#[derive(Serialize, Deserialize, Clone)]
pub(super) struct Grant {
    pub scope: Scope,
    disk: u64,
    file: u64,
}

#[cfg(windows)]
fn fixed() -> Vec<PathBuf> {
    use windows_sys::Win32::Storage::FileSystem::{GetDriveTypeW, GetLogicalDrives};
    // Both calls borrow no buffers beyond the invocation.
    let mask = unsafe { GetLogicalDrives() };
    (0..26)
        .filter(|i| mask & (1 << i) != 0)
        .filter_map(|i| {
            let name = format!("{}:\\", char::from(b'A' + i));
            let wide: Vec<_> = name.encode_utf16().chain([0]).collect();
            (unsafe { GetDriveTypeW(wide.as_ptr()) } == 3).then(|| PathBuf::from(name))
        })
        .collect()
}
#[cfg(not(windows))]
fn fixed() -> Vec<PathBuf> {
    let mut roots = vec![PathBuf::from("/")];
    // Firmlinks on a split macOS system/data volume can change device IDs.
    for name in [
        "/Users",
        "/Applications",
        "/Library",
        "/opt",
        "/private",
        "/usr/local",
    ] {
        let p = PathBuf::from(name);
        if p.is_dir() && local(&p) {
            roots.push(p)
        }
    }
    if let Ok(entries) = fs::read_dir("/Volumes") {
        for entry in entries.flatten() {
            let p = entry.path();
            if !p.symlink_metadata().is_ok_and(|m| storage::link(&m)) && local(&p) {
                roots.push(p)
            }
        }
    }
    roots
}
#[cfg(not(windows))]
fn local(p: &Path) -> bool {
    use std::os::unix::ffi::OsStrExt;
    let Ok(name) = std::ffi::CString::new(p.as_os_str().as_bytes()) else {
        return false;
    };
    // statfs initializes the output on success.
    unsafe {
        let mut info = std::mem::zeroed();
        libc::statfs(name.as_ptr(), &mut info) == 0
            && info.f_flags as u64 & libc::MNT_LOCAL as u64 != 0
    }
}
#[cfg(windows)]
fn local(p: &Path) -> bool {
    let path = PathBuf::from(pretty(p));
    fixed().iter().any(|d| path.starts_with(d))
}

impl Grant {
    pub fn new(p: &Path, scope: Scope) -> R<Self> {
        if !local(p) || !p.is_dir() || p.canonicalize().as_deref().ok() != Some(p) {
            return Err("Choose an accessible local directory");
        }
        let (disk, file, _) = storage::identity(
            p,
            &p.symlink_metadata().map_err(|_| "Location unavailable")?,
        )
        .ok_or("Cannot verify location")?;
        Ok(Self { scope, disk, file })
    }
    pub fn valid(&self, p: &Path) -> bool {
        Self::new(p, self.scope).is_ok_and(|g| g.disk == self.disk && g.file == self.file)
    }
}

impl Workspace {
    pub(super) fn propose(&mut self, scope: Scope) -> R<Value> {
        self.proposal.clear();
        let home = std::env::home_dir().ok_or("Home unavailable")?;
        let candidates = match scope {
            Scope::Home => vec![home],
            Scope::Profile | Scope::Folders => {
                let picker = rfd::FileDialog::new()
                    .set_title("Choose local project folders or a user profile");
                if scope == Scope::Profile {
                    picker
                        .set_directory(home.parent().ok_or("Profile directory unavailable")?)
                        .pick_folder()
                        .into_iter()
                        .collect()
                } else {
                    picker.pick_folders().unwrap_or_default()
                }
            }
            Scope::Users => vec![home
                .parent()
                .filter(|v| v.parent().is_some())
                .ok_or("Choose individual profiles")?
                .to_owned()],
            Scope::Computer => fixed(),
        };
        let mut denied = 0;
        for candidate in candidates {
            if !local(&candidate)
                || candidate
                    .symlink_metadata()
                    .is_ok_and(|m| storage::link(&m))
            {
                denied += 1;
                continue;
            }
            let Ok(p) = candidate.canonicalize() else {
                denied += 1;
                continue;
            };
            if p.parent().is_none() && scope != Scope::Computer {
                denied += 1;
                continue;
            }
            if let Ok(grant) = Grant::new(&p, scope) {
                self.proposal.insert(p, grant);
            } else {
                denied += 1
            }
        }
        self.ticket = self.key(Path::new(&format!("{:?}", SystemTime::now())));
        Ok(
            json!({"ticket":self.ticket,"roots":self.proposal.keys().map(|p|pretty(p)).collect::<Vec<_>>(),"denied":denied}),
        )
    }
    pub(super) fn set_roots(&mut self, file: &Path, app: &AppHandle, next: Prefs) -> R<Value> {
        let prev = std::mem::replace(&mut self.prefs, next);
        if let Err(e) = self.save(file) {
            self.prefs = prev;
            return Err(e);
        }
        self.stop();
        self.sessions.clear();
        self.passed.clear();
        self.watch = None;
        self.paths.clear();
        self.branch_cache.clear();
        self.predictions.clear();
        self.missing.clear();
        self.activities.clear();
        self.recent.clear();
        self.preview = None;
        self.trash = None;
        self.targets.clear();
        self.measured = Default::default();
        self.proposal.clear();
        self.catalog = Default::default();
        self.save_catalog(app)?;
        Ok(Value::Null)
    }
    pub(super) fn accept(
        &mut self,
        file: &Path,
        app: &AppHandle,
        ticket: String,
        replace: bool,
    ) -> R<Value> {
        if self.ticket != ticket || self.proposal.is_empty() {
            return Err("Preview locations again");
        }
        let mut next = self.prefs.clone();
        if replace {
            next.roots.clear();
            next.grants.clear()
        }
        for (p, grant) in &self.proposal {
            if !grant.valid(p) {
                return Err("Location changed");
            }
            if !next.roots.contains(p) {
                next.roots.push(p.clone())
            }
            next.grants.insert(p.clone(), grant.clone());
        }
        next.trim();
        self.set_roots(file, app, next)
    }
}
impl Prefs {
    pub(super) fn trim(&mut self) {
        self.grants.retain(|p, _| self.roots.contains(p));
        self.bases.retain(|p, _| allowed(p, &self.roots));
        self.fetched.retain(|p, _| allowed(p, &self.roots));
    }
}
