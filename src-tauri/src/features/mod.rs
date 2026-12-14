mod actions;
mod catalog;
mod inspection;
mod license;
mod locations;
mod runner;
mod studio;
mod trash;
mod versions;
use locations::{Grant, Scope};
use std::sync::Arc;
mod appearance;
mod git;
mod storage;
#[cfg(test)]
mod tests;
use git::*;
#[cfg(windows)]
mod native;

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        Mutex,
    },
    time::{SystemTime, UNIX_EPOCH},
};
use tauri::{AppHandle, Emitter, Manager};

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}
#[derive(Default, Serialize, Deserialize, Clone)]
#[serde(default)]
struct Prefs {
    roots: Vec<PathBuf>,
    grants: BTreeMap<PathBuf, Grant>,
    #[serde(deserialize_with = "appearance::read_saved")]
    appearance: appearance::Appearance,
    bases: BTreeMap<PathBuf, String>,
    fetched: BTreeMap<PathBuf, u64>,
    days: u32,
}
#[derive(Clone)]
struct Missing {
    owner: PathBuf,
    target: PathBuf,
    branch: String,
    head: String,
}
#[derive(Default)]
pub struct Workspace {
    prefs: Prefs,
    loaded: bool,
    sessions: BTreeMap<String, runner::Session>,
    passed: BTreeMap<String, String>,
    deadline: Option<u64>,
    paths: BTreeMap<String, PathBuf>,
    catalog: catalog::Catalog,
    measured: Arc<catalog::Measured>,
    job: Option<(u32, Arc<AtomicBool>)>,
    proposal: BTreeMap<PathBuf, Grant>,
    ticket: String,
    predictions: BTreeMap<String, Value>,
    trash: Option<trash::Trash>,
    targets: BTreeMap<String, (String, PathBuf)>,
    watch: Option<notify::RecommendedWatcher>,
    recent: BTreeMap<PathBuf, u64>,
    activities: Vec<Value>,
    preview: Option<actions::Preview>,
    missing: BTreeMap<String, Missing>,
    keys: std::collections::hash_map::RandomState,
    branch_cache: BTreeMap<PathBuf, (String, Vec<Value>)>,
}
#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "camelCase")]
pub enum Request {
    Runner {
        id: String,
        action: String,
        route: String,
    },
    Studio {
        request: studio::Operation,
    },
    Versions,
    ExportVersion {
        key: String,
    },
    ReviewVersion {
        id: String,
        include: Vec<String>,
    },
    SaveVersion {
        id: String,
        include: Vec<String>,
        review: String,
        label: String,
        limit: u64,
    },
    SavedVersion {
        key: String,
    },
    MarkVersion {
        key: String,
        action: String,
    },
    Recover {
        id: String,
        key: String,
        selected: Vec<String>,
        review: String,
    },
    Access,
    StartTrial,
    Activate {
        key: String,
    },
    Refresh,
    Propose {
        scope: Scope,
    },
    Accept {
        ticket: String,
        replace: bool,
    },
    Index {
        job: u32,
        full: bool,
        target: Option<String>,
    },
    Forget {
        index: usize,
    },
    GetAppearance,
    SetAppearance {
        appearance: appearance::Appearance,
    },
    Settings {
        days: u32,
    },
    Scan {
        job: u32,
        target: Option<String>,
    },
    History {
        id: String,
        page: u32,
        tip: Option<String>,
        #[serde(default)]
        query: String,
    },
    Details {
        id: String,
        oid: String,
        other: Option<String>,
    },
    Working {
        id: String,
    },
    Stashes {
        id: String,
    },
    Show {
        id: String,
        oid: String,
    },
    Compare {
        id: String,
        other: String,
    },
    Act {
        id: String,
        kind: String,
        value: String,
        extra: String,
    },
    TrashPreview {
        target: String,
    },
    TrashConfirm {
        token: String,
    },
    Preview {
        ids: Vec<String>,
    },
    Confirm {
        token: String,
    },
    Clear,
    Prune {
        key: String,
    },
}
#[tauri::command]
pub fn cancel_scan(window: tauri::Window, app: AppHandle, job: u32) {
    if window.label() != "main" {
        return;
    }
    if let Ok(mut s) = app.state::<Mutex<Workspace>>().lock() {
        if s.job.as_ref().is_some_and(|(id, _)| *id == job) {
            s.stop()
        }
    }
}
#[tauri::command]
pub async fn workspace(
    window: tauri::Window,
    app: AppHandle,
    request: Request,
) -> Result<Value, Value> {
    if window.label() != "main" {
        return Err(json!({"code":"denied","message":"Main window required"}));
    }
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<Mutex<Workspace>>();
        let mut w = state.lock().map_err(|_| "Restart required")?;
        let dir=app.path().app_local_data_dir().map_err(|_|license::IO)?.join("pro-v1");
        if matches!(request,Request::Versions|Request::ExportVersion{..}){
            let vault=versions::Vault::open(&license::private(&dir)?)?;
            if let Request::ExportVersion{key}=request{
                let save=vault.load(&key)?;
                let (p,g)=versions::destination(&save.snapshot)?;
                let s=vault.load(&key)?.snapshot;
                versions::write_copy(&p,&g,&s,&vault.blobs(&s)?)?;
                return Ok(Value::Null)
            }
            return vault.timeline()
        }
        let access=match license::access(&dir,&request,now()){
            Ok(a)=>a,
            Err(e) if matches!(request,Request::Activate{..})=>return Err(e),
            Err(e)=>{w.lock();return Err(if matches!(request,Request::Access|Request::StartTrial){e}else{license::LOCKED})}
        };
        w.authorize(&app,access.deadline());
        if matches!(request,Request::Access|Request::StartTrial|Request::Activate{..}){return Ok(json!(access))}
        w.check_access()?;
        w.load(&app)?;
        w.check_access()?;
        if let Request::Index{job,..}|Request::Scan{job,..}=&request{
            let mut worker=w.worker(*job);
            drop(w);
            return worker.background(&app,request);
        }
        w.run(&app, request)
    })
    .await
    .map_err(|_| json!({"code":"worker","message":"Worker stopped"}))?
    .map_err(|message| json!({"code":if message=="Cancelled"{"cancelled"}else if message==license::LOCKED{"locked"}else{"operation"},"message":message}))
}
fn display_name(path: &Path) -> String {
    path.file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned()
}
fn pretty(p: &Path) -> String {
    p.to_string_lossy().trim_start_matches(r"\\?\").to_owned()
}
impl Workspace {
    pub fn lock(&mut self) {
        self.stop();
        *self = Self::default();
    }
    fn check_access(&self) -> R<()> {
        if self.deadline.is_some_and(|end| now() >= end) || self.deadline.is_none() {
            Err(license::LOCKED)
        } else {
            Ok(())
        }
    }
    fn authorize(&mut self, app: &AppHandle, end: Option<u64>) {
        if self.deadline.is_some_and(|v| v <= now()) || end.is_none() {
            self.lock()
        }
        if self.deadline == end {
            return;
        }
        self.deadline = end;
        if let Some(deadline) = end.filter(|v| *v != u64::MAX) {
            let a = app.clone();
            std::thread::spawn(move || loop {
                std::thread::sleep(std::time::Duration::from_secs(
                    deadline.saturating_sub(now()).min(60),
                ));
                let state = a.state::<Mutex<Workspace>>();
                let Ok(mut w) = state.lock() else { return };
                if w.deadline != Some(deadline) {
                    return;
                }
                if now() >= deadline {
                    w.lock();
                    let _ = a.emit_to("main", "expired", ());
                    return;
                }
            });
        }
    }
    fn key(&self, p: &Path) -> String {
        use std::hash::BuildHasher;
        format!("{:016x}", self.keys.hash_one(p))
    }
    fn save(&self, path: &Path) -> R<Value> {
        let mut tmp = tempfile::NamedTempFile::new_in(path.parent().ok_or("Settings unavailable")?)
            .map_err(|_| "Cannot save preferences")?;
        serde_json::to_writer(&mut tmp, &self.prefs).map_err(|_| "Cannot encode preferences")?;
        tmp.persist(path)
            .map_err(|_| "Cannot replace preferences")?;
        Ok(Value::Null)
    }
    fn validated(&self, id: &str) -> R<PathBuf> {
        let p = self.paths.get(id).ok_or("Refresh workspace")?;
        if p.canonicalize().as_ref().ok() != Some(p)
            || !allowed(p, &self.prefs.roots)
            || (!self.prefs.grants.is_empty()
                && !self
                    .prefs
                    .grants
                    .iter()
                    .any(|(r, g)| p.starts_with(r) && g.valid(r)))
        {
            return Err("Workspace moved or unavailable");
        }
        metadata(p, &self.prefs.roots)?;
        Ok(p.clone())
    }
    #[cfg(test)]
    fn inventory(&mut self) -> Value {
        let (mut errors, mut seen) = (0, BTreeSet::new());
        let mut groups = vec![];
        let mut issues = vec![];
        let mut walk = catalog::Walk::new(self.prefs.roots.clone());
        while let Some(p) = walk.next(&AtomicBool::new(false)) {
            if p.as_os_str().is_empty() {
                continue;
            }
            if let Some(g) = self.inspect(p, &mut seen, &mut issues, &mut errors) {
                groups.push(g)
            }
        }
        json!({"groups":groups,"errors":errors+walk.errors,"issues":issues})
    }
    fn inspect(
        &mut self,
        p: PathBuf,
        seen: &mut BTreeSet<PathBuf>,
        issues: &mut Vec<Value>,
        errors: &mut usize,
    ) -> Option<Value> {
        let common = match metadata(&p, &self.prefs.roots) {
            Ok(v) => v,
            Err(e) => {
                if issues.len() < 100 {
                    issues.push(json!([pretty(&p), e]));
                }
                *errors += 1;
                return None;
            }
        };
        if !seen.insert(common.clone()) {
            return None;
        }
        let Ok(raw) = git(&p, &["worktree", "list", "--porcelain", "-z"]) else {
            *errors += 1;
            return None;
        };
        let base = self
            .prefs
            .bases
            .get(&common)
            .cloned()
            .or_else(|| {
                git(&p, &["symbolic-ref", "refs/remotes/origin/HEAD"])
                    .ok()
                    .filter(|r| {
                        r.starts_with("refs/remotes/")
                            && git(&p, &["show-ref", "--verify", r]).is_ok()
                    })
            })
            .or_else(|| {
                ["refs/heads/main", "refs/heads/master"]
                    .into_iter()
                    .find(|r| git(&p, &["show-ref", "--verify", r]).is_ok())
                    .map(String::from)
            })
            .unwrap_or_default();
        let mut rows = vec![];
        for (index, record) in raw.split("\0\0").filter(|v| !v.is_empty()).enumerate() {
            let parts: Vec<_> = record.split('\0').collect();
            let field = |s: &str| parts.iter().find_map(|v| v.strip_prefix(s)).unwrap_or("");
            let original = PathBuf::from(field("worktree "));
            let path = catalog::registered(&original, &self.prefs.roots);
            let mut state = "Ready";
            let mut id = String::new();
            if parts.contains(&"bare") {
                state = "Bare"
            } else if !allowed(&path, &self.prefs.roots) || !path.exists() {
                state = if catalog::within(&original, &self.prefs.roots)
                    && original
                        .parent()
                        .and_then(|v| v.canonicalize().ok())
                        .is_some_and(|v| allowed(&v, &self.prefs.roots))
                    && !original.exists()
                {
                    "Missing"
                } else {
                    "Approval required"
                }
            } else if metadata(&path, &self.prefs.roots).ok().as_ref() != Some(&common) {
                state = "Broken"
            } else {
                id = self.key(&path);
                self.paths.insert(id.clone(), path.clone());
            }
            let files = if id.is_empty() {
                None
            } else {
                changes(&path, false).ok()
            };
            if files.is_none() && state == "Ready" {
                state = "Inaccessible"
            }
            let last = self.recent.get(&path).copied().unwrap_or_default();
            let branch = field("branch refs/heads/");
            let head = field("HEAD ");
            let locked = parts.iter().any(|s| s.starts_with("locked"));
            let prunable = parts.iter().any(|s| s.starts_with("prunable"));
            let prune = if state == "Missing"
                && index > 0
                && prunable
                && !locked
                && !branch.is_empty()
                && valid_oid(head)
            {
                let key = self.key(&path);
                self.missing.insert(
                    key.clone(),
                    Missing {
                        owner: p.clone(),
                        target: path.clone(),
                        branch: branch.into(),
                        head: head.into(),
                    },
                );
                Some(key)
            } else {
                None
            };
            let agent = if !id.is_empty() {
                git(&path, &["config", "--worktree", "--get", "worktree.agent"])
                    .ok()
                    .filter(|s| {
                        matches!(
                            s.as_str(),
                            "Cursor" | "Claude Code" | "Codex" | "Antigravity"
                        ) && git(
                            &path,
                            &["config", "--local", "--bool", "extensions.worktreeConfig"],
                        )
                        .as_deref()
                            == Ok("true")
                    })
            } else {
                None
            };
            let committed = if id.is_empty() || base.is_empty() {
                None
            } else {
                git(
                    &path,
                    &[
                        "diff",
                        "--no-ext-diff",
                        "--no-textconv",
                        "--name-only",
                        "-z",
                        &format!("{base}...HEAD"),
                        "--",
                    ],
                )
                .ok()
                .map(|v| {
                    v.split_terminator('\0')
                        .map(str::to_owned)
                        .collect::<Vec<_>>()
                })
            };
            let tip = if id.is_empty() {
                None
            } else {
                git(&path, &["log", "-1", "--format=%s", "HEAD", "--"]).ok()
            };
            rows.push(json!({"tip":tip,"id":id,"path":pretty(&path),"name":display_name(&path),"branch":branch,"head":head,"main":index==0,"locked":locked,"state":state,"files":files,"last":last,"prunable":prunable,"prune":prune,"agent":agent,"committed":committed}));
        }
        let signature = git(
            &p,
            &[
                "for-each-ref",
                "--format=%(refname) %(objectname) %(upstream)",
                "refs/heads/",
                "refs/remotes/",
            ],
        )
        .map(|v| format!("{base}\n{v}"));
        let cached = self
            .branch_cache
            .get(&common)
            .filter(|(saved, _)| signature.as_ref().ok() == Some(saved));
        let branches = if let Some((_, rows)) = cached {
            rows.clone()
        } else {
            branches(&p, &base)
                .inspect(|result| {
                    if let Ok(key) = signature {
                        self.branch_cache
                            .insert(common.clone(), (key, result.clone()));
                    }
                })
                .unwrap_or_else(|_| {
                    *errors += 1;
                    vec![]
                })
        };
        let commits = git(&p, &["rev-list", "--all", "--count"])
            .ok()
            .and_then(|s| s.parse::<u64>().ok());
        let base_oid = if base.is_empty() {
            None
        } else {
            git(&p, &["rev-parse", "--verify", &base]).ok()
        };
        let predictions = self.predict(&p, &rows, base_oid.as_deref());
        let remotes = git(
            &p,
            &[
                "for-each-ref",
                "--format=%(refname:short)%09%(objectname)",
                "refs/remotes/",
            ],
        )
        .unwrap_or_default()
        .lines()
        .filter_map(|s| {
            s.split_once('\t')
                .map(|(name, oid)| json!({"name":name,"oid":oid}))
        })
        .collect::<Vec<_>>();
        Some(
            json!({"project":versions::identity(&common).ok(),"predictions":predictions,"remotes":remotes,"commits":commits,"baseOid":base_oid,"explicitBase":self.prefs.bases.contains_key(&common),"name":display_name(if common.ends_with(".git"){common.parent().unwrap_or(&common)}else{&common}),"key":pretty(&common),"rows":rows,"branches":branches,"base":base,"fetched":self.prefs.fetched.get(&common)}),
        )
    }
    fn load(&mut self, app: &AppHandle) -> R<()> {
        if self.loaded {
            return Ok(());
        }
        let dir = app
            .path()
            .app_config_dir()
            .map_err(|_| "Preferences unavailable")?;
        fs::create_dir_all(&dir).map_err(|_| "Cannot access settings")?;
        let file = dir.join("preferences-v1.json");
        if !self.loaded {
            if file.exists() {
                self.prefs = serde_json::from_slice(
                    &fs::read(&file).map_err(|_| "Cannot read preferences")?,
                )
                .map_err(|_| {
                    "Preferences damaged. Restore preferences-v1.json or move it aside."
                })?;
            }
            self.load_catalog(app);
            for p in &self.prefs.roots {
                if !self.prefs.grants.contains_key(p) {
                    if let Ok(g) = Grant::new(p, Scope::Folders) {
                        self.prefs.grants.insert(p.clone(), g);
                    }
                }
            }
            self.save(&file)?;
            self.loaded = true;
        }
        Ok(())
    }
    fn run(&mut self, app: &AppHandle, req: Request) -> R<Value> {
        let file = app
            .path()
            .app_config_dir()
            .map_err(|_| "Preferences unavailable")?
            .join("preferences-v1.json");
        use Request::*;
        match req {
            Access | StartTrial | Activate { .. } => Err(license::LOCKED),
            Versions | ExportVersion { .. } => Err(license::LOCKED),
            ReviewVersion { id, include } => {
                let (s, _) = self.capture(&id, &include)?;
                let untracked = git(
                    &self.validated(&id)?,
                    &["ls-files", "--others", "--exclude-standard", "-z"],
                )?;
                Ok(
                    json!({"review":versions::digest(&s)?,"snapshot":s,"untracked":untracked.split_terminator('\0').filter(|v|versions::safe(v)).collect::<Vec<_>>()}),
                )
            }
            SaveVersion {
                id,
                include,
                review,
                label,
                limit,
            } => {
                let (s, b) = self.capture(&id, &include)?;
                if versions::digest(&s)? != review {
                    return Err("Contents changed. Review again.");
                }
                let dir = app
                    .path()
                    .app_local_data_dir()
                    .map_err(|_| license::IO)?
                    .join("pro-v1");
                let vault = versions::Vault::open(&dir)?;
                self.check_access()?;
                Ok(json!(vault.publish(s, &b, label, limit)?))
            }
            SavedVersion { key } => {
                let v = versions::Vault::open(
                    &app.path()
                        .app_local_data_dir()
                        .map_err(|_| license::IO)?
                        .join("pro-v1"),
                )?;
                let s = v.load(&key)?.snapshot;
                v.blobs(&s)?;
                Ok(json!(s))
            }
            MarkVersion { key, action } => versions::Vault::open(
                &app.path()
                    .app_local_data_dir()
                    .map_err(|_| license::IO)?
                    .join("pro-v1"),
            )?
            .mark(self, &key, &action),
            Recover {
                id,
                key,
                selected,
                review,
            } => {
                let v = versions::Vault::open(
                    &app.path()
                        .app_local_data_dir()
                        .map_err(|_| license::IO)?
                        .join("pro-v1"),
                )?;
                let saved = v.load(&key)?.snapshot;
                let (mut s, _) = self.capture(&id, &[])?;
                if versions::digest(&s)? != review {
                    return Err("Review current files again");
                }
                versions::combine(&mut s, &saved, &selected)?;
                let (p, g) = versions::destination(&s)?;
                let (current, mut b) = self.capture(&id, &[])?;
                if versions::digest(&current)? != review {
                    return Err("Checkout changed");
                }
                b.extend(v.blobs(&saved)?);
                self.check_access()?;
                versions::write_copy(&p, &g, &s, &b)?;
                Ok(Value::Null)
            }
            Runner { id, action, route } => self.runner(&id, &action, &route),
            Studio { request } => self.studio(
                &file,
                &app.path()
                    .app_local_data_dir()
                    .map_err(|_| license::IO)?
                    .join("pro-v1"),
                request,
                actions::approve,
            ),
            Refresh => Ok(self.snapshot()),
            Propose { scope } => self.propose(scope),
            Accept { ticket, replace } => self.accept(&file, app, ticket, replace),
            Forget { index } => {
                let mut next = self.prefs.clone();
                if index >= next.roots.len() {
                    return Err("Refresh locations");
                }
                next.roots.remove(index);
                next.trim();
                self.set_roots(&file, app, next)
            }
            Index { .. } | Scan { .. } => Err("Background job required"),
            GetAppearance => Ok(json!(self.prefs.appearance)),
            SetAppearance { appearance } => self.save_appearance(&file, appearance),
            Settings { days } => {
                self.prefs.days = days.clamp(1, 3650);
                self.save(&file)
            }
            Clear => {
                self.activities.clear();
                Ok(Value::Null)
            }
            History {
                id,
                page,
                tip,
                query,
            } => Ok(json!(history(
                &self.validated(&id)?,
                page,
                tip.as_deref(),
                &query
            )?)),
            Details { id, oid, other } => {
                inspection::details(&self.validated(&id)?, &oid, other.as_deref())
            }
            Working { id } => inspection::working(&self.validated(&id)?),
            Stashes { id } => Ok(json!(git(
                &self.validated(&id)?,
                &["stash", "list", "--format=%H%x09%gs"]
            )?)),
            Show { id, oid } => {
                if !valid_oid(&oid) {
                    return Err("Invalid commit");
                }
                Ok(json!(git(
                    &self.validated(&id)?,
                    &[
                        "show",
                        "--no-ext-diff",
                        "--no-textconv",
                        "--first-parent",
                        "--stat",
                        "-p",
                        &oid,
                        "--"
                    ]
                )?
                .chars()
                .take(100000)
                .collect::<String>()))
            }
            Compare { id, other } => {
                let p = self.validated(&id)?;
                let q = self.validated(&other)?;
                if metadata(&p, &self.prefs.roots)? != metadata(&q, &self.prefs.roots)? {
                    return Err("Different repositories");
                }
                let head = git(&q, &["rev-parse", "HEAD"])?;
                let result = git(
                    &p,
                    &["merge-tree", "--write-tree", "--name-only", "HEAD", &head],
                )?;
                Ok(json!(result.split_once('\n').map(|v| v.1).unwrap_or(
                    "No conflicts predicted for committed changes."
                )))
            }
            Act {
                id,
                kind,
                value,
                extra,
            } => self.act(&file, &id, &kind, &value, &extra),
            TrashPreview { target } => self.trash_preview(target),
            TrashConfirm { token } => self.trash_confirm(token),
            Preview { ids } => self.preview(ids),
            Prune { key } => self.prune(&key),
            Confirm { token } => self.confirm(token),
        }
    }
}
fn valid_oid(v: &str) -> bool {
    matches!(v.len(), 40 | 64) && v.bytes().all(|x| x.is_ascii_hexdigit())
}
fn pick(title: &str) -> Option<PathBuf> {
    rfd::FileDialog::new().set_title(title).pick_folder()
}
