use super::*;
use notify::Watcher;

#[derive(Default, Clone, Serialize, Deserialize)]
pub(super) struct Catalog {
    roots: Vec<PathBuf>,
    projects: BTreeMap<String, PathBuf>,
    groups: Vec<Value>,
    complete: bool,
    errors: usize,
    issues: Vec<Value>,
    updated: u64,
}

// Compare the spelling from Git before attempting to resolve any registration.
pub fn within(path: &Path, roots: &[PathBuf]) -> bool {
    !path
        .components()
        .any(|c| matches!(c, std::path::Component::ParentDir))
        && roots
            .iter()
            .any(|r| path.starts_with(r) || Path::new(&pretty(path)).starts_with(pretty(r)))
}
pub fn registered(path: &Path, roots: &[PathBuf]) -> PathBuf {
    if within(path, roots) {
        if let Ok(p) = path.canonicalize() {
            if allowed(&p, roots) && Path::new(&pretty(&p)) == Path::new(&pretty(path)) {
                return p;
            }
        }
    }
    path.to_owned()
}
pub struct Walk {
    pending: Vec<PathBuf>,
    pub errors: usize,
    count: usize,
}
impl Walk {
    pub fn new(mut pending: Vec<PathBuf>) -> Self {
        pending.sort();
        let mut roots: Vec<PathBuf> = vec![];
        for p in pending {
            if !roots.iter().any(|r| {
                p.starts_with(r) && p.metadata().is_ok_and(|m| storage::same_volume(r, &m))
            }) {
                roots.push(p)
            }
        }
        Self {
            pending: roots,
            count: 0,
            errors: 0,
        }
    }
    // Return periodically even for subtrees without repositories.
    pub fn next(&mut self, stop: &AtomicBool) -> Option<PathBuf> {
        while !stop.load(Ordering::Relaxed) {
            let p = self.pending.pop()?;
            self.count += 1;
            if p.canonicalize().as_deref().ok() != Some(&p) {
                self.errors += 1;
                continue;
            }
            let dot = p.join(".git").symlink_metadata().is_ok();
            if !dot
                && p.join("HEAD").symlink_metadata().is_ok_and(|m| m.is_file())
                && p.join("objects")
                    .symlink_metadata()
                    .is_ok_and(|m| m.is_dir())
            {
                return Some(p);
            }
            match fs::read_dir(&p) {
                Err(_) => self.errors += 1,
                Ok(entries) => {
                    for e in entries {
                        if stop.load(Ordering::Relaxed) {
                            return None;
                        }
                        let Ok(e) = e else {
                            self.errors += 1;
                            continue;
                        };
                        if e.file_name() == ".git" {
                            continue;
                        }
                        match e.file_type() {
                            Ok(t) if t.is_dir() => {
                                let Ok(m) = e.path().symlink_metadata() else {
                                    self.errors += 1;
                                    continue;
                                };
                                if !storage::link(&m) && storage::same_volume(&p, &m) {
                                    self.pending.push(e.path())
                                }
                            }
                            Err(_) => self.errors += 1,
                            _ => {}
                        }
                    }
                }
            }
            if dot {
                return Some(p);
            }
            if self.count.is_multiple_of(256) {
                return Some(PathBuf::new());
            }
        }
        None
    }
}

#[derive(Default)]
pub(super) struct Measured {
    trees: BTreeMap<String, Value>,
    counts: BTreeMap<String, u64>,
}

static WORK: Mutex<()> = Mutex::new(());
impl Workspace {
    pub(super) fn stop(&mut self) {
        if let Some((_, flag)) = self.job.take() {
            flag.store(true, Ordering::Relaxed)
        }
    }
    pub(super) fn worker(&mut self, job: u32) -> Self {
        self.stop();
        self.job = Some((job, Arc::new(AtomicBool::new(false))));
        let mut prefs = self.prefs.clone();
        prefs
            .roots
            .retain(|p| prefs.grants.get(p).is_some_and(|g| g.valid(p)));
        Self {
            prefs,
            deadline: self.deadline,
            job: self.job.clone(),
            keys: self.keys.clone(),
            catalog: self.catalog.clone(),
            paths: self.paths.clone(),
            missing: self.missing.clone(),
            targets: self.targets.clone(),
            measured: self.measured.clone(),
            recent: self.recent.clone(),
            branch_cache: self.branch_cache.clone(),
            predictions: self.predictions.clone(),
            ..Self::default()
        }
    }
    pub(super) fn snapshot(&self) -> Value {
        let c = &self.catalog;
        json!({"groups":c.groups,"errors":c.errors,"issues":c.issues,"updated":c.updated,"complete":c.complete,
        "roots":self.prefs.roots.iter().map(|p|pretty(p)).collect::<Vec<_>>(),"days":self.prefs.days,"git":cmd("git").arg("--version").output().is_ok_and(|v|v.status.success()),"watching":self.watch.is_some(),"activity":self.activities,"editors":actions::editors().keys().collect::<Vec<_>>()})
    }
    pub(super) fn load_catalog(&mut self, app: &AppHandle) {
        let Ok(dir) = app.path().app_config_dir() else {
            return;
        };
        if let Some(mut c) = fs::read(dir.join("catalog-v1.json"))
            .ok()
            .and_then(|bytes| serde_json::from_slice::<Catalog>(&bytes).ok())
            .filter(|c| {
                c.roots == self.prefs.roots
                    && c.roots.iter().all(|root| {
                        self.prefs
                            .grants
                            .get(root)
                            .is_some_and(|grant| grant.valid(root))
                    })
            })
        {
            for g in &mut c.groups {
                g["cached"] = json!(true)
            }
            self.catalog = c;
        }
    }
    pub(super) fn save_catalog(&self, app: &AppHandle) -> R<()> {
        let dir = app
            .path()
            .app_config_dir()
            .map_err(|_| "Catalog unavailable")?;
        let mut c = self.catalog.clone();
        c.roots = self.prefs.roots.clone();
        c.issues.clear();
        for g in &mut c.groups {
            g["predictions"] = json!([]);
            if let Some(rows) = g["rows"].as_array_mut() {
                for r in rows {
                    for k in ["files", "committed", "prune", "tip"] {
                        r[k] = Value::Null
                    }
                    r["id"] = json!("");
                    if r["state"] != "Bare" {
                        r["state"] = json!("Refreshing");
                    }
                }
            }
        }
        let mut tmp =
            tempfile::NamedTempFile::new_in(dir.clone()).map_err(|_| "Catalog unavailable")?;
        serde_json::to_writer(&mut tmp, &c).map_err(|_| "Catalog unavailable")?;
        tmp.persist(dir.join("catalog-v1.json"))
            .map_err(|_| "Catalog unavailable")?;
        Ok(())
    }
    fn observe(&mut self, app: &AppHandle) {
        let mut roots: Vec<_> = self
            .prefs
            .roots
            .iter()
            .filter(|p| {
                self.prefs
                    .grants
                    .get(*p)
                    .is_some_and(|g| g.scope == Scope::Folders && g.valid(p))
            })
            .cloned()
            .collect();
        roots.extend(self.paths.values().cloned());
        let a = app.clone();
        let Ok(mut watch) = notify::recommended_watcher(move |e: notify::Result<notify::Event>| {
            if let Ok(ev) = e {
                if ev.kind.is_access() {
                    return;
                }
                let mut ids = BTreeSet::new();
                let mut discover = false;
                {
                    let state = a.state::<Mutex<Workspace>>();
                    let Ok(mut s) = state.try_lock() else { return };
                    if s.check_access().is_err() {
                        return;
                    }
                    for path in ev.paths {
                        if path.components().any(|c| {
                            matches!(
                                c.as_os_str().to_str(),
                                Some("node_modules" | ".next" | "dist" | "target" | ".cache")
                            )
                        }) {
                            continue;
                        }
                        if path.file_name().is_some_and(|f| f == ".git") {
                            discover = true
                        }
                        let matches: Vec<_> = s
                            .paths
                            .iter()
                            .filter(|(_, p)| path.starts_with(p))
                            .map(|(id, p)| (id.clone(), p.clone()))
                            .collect();
                        if matches.is_empty()
                            && (path.is_dir() || !path.exists())
                            && s.prefs.roots.iter().any(|r| path.starts_with(r))
                        {
                            discover = true
                        }
                        for (id, p) in matches {
                            let t = now();
                            if s.recent.insert(p.clone(), t) != Some(t) {
                                s.activities
                                    .insert(0, json!({"name":display_name(&p),"time":t}));
                                s.activities.truncate(100);
                            }
                            ids.insert(id);
                        }
                    }
                }
                if discover || !ids.is_empty() {
                    let _ = a.emit_to("main", "changed", json!({"ids":ids,"discover":discover}));
                }
            }
        }) else {
            return;
        };
        roots.sort();
        let mut watched: Vec<PathBuf> = vec![];
        for root in roots {
            if root.parent().is_none() || watched.iter().any(|r| root.starts_with(r)) {
                continue;
            }
            if watch.watch(&root, notify::RecursiveMode::Recursive).is_ok() {
                watched.push(root)
            }
        }
        self.watch = (!watched.is_empty()).then_some(watch)
    }
    pub(super) fn background(&mut self, app: &AppHandle, req: Request) -> R<Value> {
        let _permit = WORK.lock().map_err(|_| "Worker unavailable")?;
        let (job, stop) = self.job.clone().ok_or("Cancelled")?;
        let deadline = self.deadline;
        let check = || {
            if deadline.is_some_and(|v| now() >= v) {
                return Err(license::LOCKED);
            }
            if stop.load(Ordering::Relaxed) {
                Err("Cancelled")
            } else {
                Ok(())
            }
        };
        check()?;
        let _scope = git::Cancellation::enter(stop.clone());
        let state = app.state::<Mutex<Workspace>>();
        let mut errors = self
            .prefs
            .grants
            .len()
            .saturating_sub(self.prefs.roots.len());
        if let Request::Scan { target, .. } = &req {
            let selected = target
                .as_ref()
                .and_then(|id| self.paths.get(id))
                .and_then(|p| metadata(p, &self.prefs.roots).ok());
            let mut reuse = selected.is_some() && !self.measured.trees.is_empty();
            loop {
                let mut scan = storage::Scan {
                    stop: stop.clone(),
                    ..Default::default()
                };
                let mut trees = BTreeMap::new();
                let mut targets = BTreeMap::new();
                let mut counts = BTreeMap::new();
                let progress = |count| {
                    let _ = app.emit_to(
                        "main",
                        "progress",
                        json!({"job":job,"count":count,"phase":"Measuring"}),
                    );
                };
                // Bare repositories have no checkout to drive Git-data measurement.
                for p in self.catalog.projects.values() {
                    check()?;
                    if let Ok(common) = metadata(p, &self.prefs.roots) {
                        if &common == p {
                            let before = scan.count;
                            match scan.walk(p, false, 0, &progress) {
                                Ok(t) => {
                                    trees.insert(pretty(p), t);
                                    counts.insert(pretty(p), scan.count - before);
                                }
                                Err(_) => scan.errors += 1,
                            }
                        }
                    }
                }
                for id in self.paths.keys() {
                    check()?;
                    let Ok(p) = self.validated(id) else {
                        scan.errors += 1;
                        continue;
                    };
                    let Ok(common) = metadata(&p, &self.prefs.roots) else {
                        scan.errors += 1;
                        continue;
                    };
                    let key = pretty(&common);
                    let before = scan.count;
                    if reuse
                        && selected.as_ref() != Some(&common)
                        && self.measured.trees.contains_key(&key)
                        && self.measured.trees.contains_key(id)
                    {
                        trees.insert(key.clone(), self.measured.trees[&key].clone());
                        trees.insert(id.clone(), self.measured.trees[id].clone());
                        counts.insert(id.clone(), self.measured.counts[id]);
                        targets.extend(
                            self.targets
                                .iter()
                                .filter(|(_, (owner, _))| owner == id)
                                .map(|(k, v)| (k.clone(), v.clone())),
                        );
                        continue;
                    }
                    if let std::collections::btree_map::Entry::Vacant(e) =
                        trees.entry(pretty(&common))
                    {
                        match scan.walk(&common, false, 0, &progress) {
                            Ok(t) => {
                                e.insert(t);
                            }
                            Err(_) => scan.errors += 1,
                        }
                    }
                    match scan.measure(&p, &progress) {
                        Ok(t) => {
                            trees.insert(id.clone(), t);
                        }
                        Err(_) => scan.errors += 1,
                    }
                    counts.insert(id.clone(), scan.count - before);
                    targets.extend(
                        std::mem::take(&mut scan.targets)
                            .into_iter()
                            .map(|(k, p)| (k, (id.clone(), p))),
                    );
                }
                if reuse && scan.shared > 0 {
                    reuse = false;
                    continue;
                }
                let mut live = state.lock().map_err(|_| "Worker unavailable")?;
                check()?;
                live.targets = targets;
                live.trash = None;
                let answer = json!({"trees":trees,"errors":scan.errors,"shared":scan.shared,"count":counts.values().sum::<u64>(),"job":job});
                for g in &mut live.catalog.groups {
                    let mut size = g["key"]
                        .as_str()
                        .and_then(|key| trees.get(key))
                        .and_then(|t| t["size"].as_u64());
                    if let Some(rows) = g["rows"].as_array_mut() {
                        for r in rows {
                            if r["state"] == "Bare" {
                                continue;
                            }
                            let bytes = r["id"]
                                .as_str()
                                .and_then(|id| trees.get(id))
                                .and_then(|t| t["size"].as_u64());
                            r["measured"] = json!(bytes);
                            size = size.zip(bytes).map(|(a, b)| a + b)
                        }
                    }
                    g["measured"] = json!(size);
                }
                live.measured = if scan.errors == 0 && scan.shared == 0 {
                    Arc::new(Measured { trees, counts })
                } else {
                    Default::default()
                };
                live.save_catalog(app)?;
                return Ok(answer);
            }
        }
        let Request::Index { full, target, .. } = req else {
            return Err("Unknown job");
        };
        let mut issues = vec![];
        let mut seen = BTreeSet::new();
        let mut known: Vec<_> = self
            .catalog
            .projects
            .values()
            .filter(|p| allowed(p, &self.prefs.roots))
            .cloned()
            .collect();
        let mut c = Catalog::default();
        let selected = target
            .as_ref()
            .and_then(|id| self.paths.get(id))
            .and_then(|p| metadata(p, &self.prefs.roots).ok())
            .map(|p| pretty(&p));
        if let Some(key) = selected.filter(|k| {
            !full && errors == 0 && self.catalog.projects.contains_key(k) && self.catalog.complete
        }) {
            c = self.catalog.clone();
            c.groups.retain(|g| g["key"] != key);
            known = c.projects.remove(&key).into_iter().collect();
            errors = c.errors;
            issues = c.issues.clone();
            self.paths.retain(|id, _| {
                c.groups.iter().any(|g| {
                    g["rows"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .any(|r| r["id"] == *id)
                })
            });
            self.missing.retain(|_, item| !known.contains(&item.owner));
        } else {
            self.paths.clear();
            self.missing.clear();
        }
        let mut roots = if full || !self.catalog.complete {
            self.prefs.roots.clone()
        } else {
            vec![]
        };
        if !full && target.as_deref() == Some("folders") {
            roots.extend(
                self.prefs
                    .roots
                    .iter()
                    .filter(|p| self.prefs.grants[*p].scope == Scope::Folders)
                    .cloned(),
            )
        }
        let mut walk = Walk::new(roots);
        let mut total = c
            .groups
            .iter()
            .map(|g| g["rows"].as_array().map_or(0, Vec::len))
            .sum::<usize>();
        loop {
            check()?;
            let Some(p) = known.pop().or_else(|| walk.next(&stop)) else {
                break;
            };
            if !p.as_os_str().is_empty()
                && allowed(&p, &self.prefs.roots)
                && p.canonicalize().as_ref().ok() == Some(&p)
            {
                if let Some(g) = self.inspect(p.clone(), &mut seen, &mut issues, &mut errors) {
                    let key = g["key"].as_str().ok_or("Missing project")?.to_owned();
                    let main = g["rows"]
                        .as_array()
                        .and_then(|rows| rows.iter().find(|r| r["main"] == true))
                        .and_then(|r| r["id"].as_str())
                        .and_then(|id| self.paths.get(id))
                        .cloned()
                        .unwrap_or(p);
                    c.projects.insert(key, main);
                    total += g["rows"].as_array().map_or(0, Vec::len);
                    let mut live = state.lock().map_err(|_| "Worker unavailable")?;
                    check()?;
                    for row in g["rows"].as_array().into_iter().flatten() {
                        if let Some(id) = row["id"].as_str() {
                            if let Some(path) = self.paths.get(id) {
                                live.paths.insert(id.into(), path.clone());
                            }
                        }
                    }
                    let _ = app.emit_to("main", "project", json!({"job":job,"group":g}));
                    c.groups.push(g);
                }
            }
            let _=app.emit_to("main","progress",json!({"job":job,"count":walk.count,"phase":"Discovering","projects":c.groups.len(),"worktrees":total,"errors":walk.errors+errors}));
        }
        let mut live = state.lock().map_err(|_| "Worker unavailable")?;
        check()?;
        c.complete = true;
        c.updated = now();
        c.errors = errors + walk.errors;
        c.issues = issues;
        live.catalog = c;
        let changed = live.paths != self.paths;
        live.paths = std::mem::take(&mut self.paths);
        live.missing = std::mem::take(&mut self.missing);
        live.branch_cache = std::mem::take(&mut self.branch_cache);
        live.predictions = std::mem::take(&mut self.predictions);
        live.save_catalog(app)?;
        if changed || full || live.watch.is_none() || target.is_none() {
            live.observe(app);
        }
        Ok(live.snapshot())
    }
}
