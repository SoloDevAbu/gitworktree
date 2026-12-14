use super::*;
use std::time::Instant;
pub struct Preview {
    token: String,
    time: Instant,
    items: Vec<(String, Value)>,
}
pub fn editors() -> BTreeMap<String, PathBuf> {
    let mut found = BTreeMap::new();
    #[cfg(windows)]
    for (name, folder, exe) in [
        ("VS Code", "Microsoft VS Code", "Code.exe"),
        ("Cursor", "cursor", "Cursor.exe"),
        ("Antigravity", "Antigravity", "Antigravity.exe"),
    ] {
        for root in [
            std::env::var_os("ProgramFiles").map(PathBuf::from),
            std::env::var_os("LOCALAPPDATA").map(|v| PathBuf::from(v).join("Programs")),
        ]
        .into_iter()
        .flatten()
        {
            let p = root.join(folder).join(exe);
            if p.is_file() {
                found.insert(name.to_owned(), p);
            }
        }
    }
    #[cfg(target_os = "macos")]
    for (name, app) in [
        ("VS Code", "Visual Studio Code"),
        ("Cursor", "Cursor"),
        ("Antigravity", "Antigravity"),
    ] {
        let p = PathBuf::from(format!("/Applications/{app}.app"));
        if p.exists() {
            found.insert(name.to_owned(), p);
        }
    }
    found
}
fn launch(p: &Path, name: &str) -> R<()> {
    #[cfg(windows)]
    let mut c = match name {
        "Terminal" => {
            let mut c = std::process::Command::new("powershell.exe");
            c.arg("-NoProfile").current_dir(p);
            c
        }
        "Explorer" => {
            let mut c = cmd("explorer.exe");
            c.arg(pretty(p));
            c
        }
        _ => {
            let mut c =
                std::process::Command::new(editors().get(name).ok_or("Editor unavailable")?);
            c.arg(pretty(p));
            c
        }
    };
    #[cfg(target_os = "macos")]
    let mut c = {
        let mut c = cmd("/usr/bin/open");
        match name {
            "Terminal" => {
                c.args(["-a", "Terminal"]);
            }
            "Explorer" => {}
            _ => {
                c.arg("-a")
                    .arg(editors().get(name).ok_or("Editor unavailable")?);
            }
        }
        c.arg(p);
        c
    };
    c.spawn().map_err(|_| "Cannot launch application")?;
    Ok(())
}
#[cfg(windows)]
pub(super) fn approve(text: &str) -> R<()> {
    native::approve(text)
}
#[cfg(not(windows))]
pub(super) fn approve(text: &str) -> R<()> {
    if rfd::MessageDialog::new()
        .set_title("Confirm Git operation")
        .set_description(text)
        .set_buttons(rfd::MessageButtons::OkCancel)
        .show()
        == rfd::MessageDialogResult::Ok
    {
        Ok(())
    } else {
        Err("Cancelled")
    }
}
fn branch(p: &Path, s: &str) -> R<()> {
    if s.is_empty()
        || s.starts_with('-')
        || s.starts_with('@')
        || git(p, &["check-ref-format", &format!("refs/heads/{s}")]).is_err()
    {
        return Err("Invalid branch name");
    }
    Ok(())
}
fn safe_ref(p: &Path, name: &str, base: &str) -> R<String> {
    branch(p, name)?;
    let reference = format!("refs/heads/{name}");
    if base.is_empty() || base == reference {
        return Err("Choose a different base branch");
    }
    let oid = git(p, &["rev-parse", "--verify", &reference])?;
    let up = git(p, &["for-each-ref", "--format=%(upstream)", &reference])?;
    if !up.starts_with("refs/remotes/") || up.contains('\n') {
        return Err("No verified upstream");
    }
    for target in [base, &up] {
        if !matches!(distance(p, &oid, target), Some([0, _])) {
            return Err("Unmerged, unpublished or unknown commits");
        }
    }
    Ok(oid)
}
impl Workspace {
    fn missing_registration(&self, item: &Missing) -> R<PathBuf> {
        let common = metadata(&item.owner, &self.prefs.roots)?;
        let parent = item
            .target
            .parent()
            .ok_or("Parent unavailable")?
            .canonicalize()
            .map_err(|_| "Parent unavailable")?;
        if !allowed(&parent, &self.prefs.roots)
            || !item
                .target
                .symlink_metadata()
                .is_err_and(|e| e.kind() == std::io::ErrorKind::NotFound)
        {
            return Err("Cannot verify absence");
        }
        let base = self
            .prefs
            .bases
            .get(&common)
            .ok_or("Choose a base branch first")?;
        if safe_ref(&item.owner, &item.branch, base)? != item.head {
            return Err("Branch changed");
        }
        let registrations = common.join("worktrees");
        if registrations.canonicalize().as_ref().ok() != Some(&registrations) {
            return Err("Invalid registration directory");
        }
        for e in fs::read_dir(&registrations)
            .map_err(|_| "Cannot read registrations")?
            .flatten()
        {
            let dir = e.path();
            if dir.canonicalize().as_ref().ok() != Some(&dir) {
                continue;
            }
            let Ok(target) = fs::read_to_string(dir.join("gitdir")) else {
                continue;
            };
            if Path::new(target.trim_end()) != item.target.join(".git") {
                continue;
            }
            let head = fs::read_to_string(dir.join("HEAD")).map_err(|_| "Missing HEAD")?;
            if head.trim_end() != format!("ref: refs/heads/{}", item.branch) {
                return Err("Registration changed");
            }
            for file in fs::read_dir(&dir).map_err(|_| "Cannot inspect registration")? {
                let file = file.map_err(|_| "Cannot verify registration")?;
                if !matches!(
                    file.file_name().to_str(),
                    Some("HEAD" | "gitdir" | "index" | "logs" | "commondir" | "ORIG_HEAD")
                ) || file
                    .file_type()
                    .map_err(|_| "Unknown registration")?
                    .is_symlink()
                {
                    return Err("Locked or nonstandard registration");
                }
            }
            let mut scan = storage::Scan::default();
            scan.walk(&dir, false, 0, &|_| {})?;
            if scan.links > 0 || scan.errors > 0 || now().saturating_sub(scan.newest) < 86400 * 30 {
                return Err("Recent or uncertain registration");
            }
            git(
                &item.owner,
                &[
                    &format!("--git-dir={}", pretty(&dir)),
                    "diff-index",
                    "--cached",
                    "--quiet",
                    &item.head,
                    "--",
                ],
            )?;
            return Ok(dir);
        }
        Err("No exact stale registration")
    }
    pub(super) fn prune(&self, key: &str) -> R<Value> {
        let item = self.missing.get(key).ok_or("Refresh first")?;
        let dir = self.missing_registration(item)?;
        let target = pretty(&item.target);
        approve(&format!("Remove only the stale Git registration {} for {target}? Confirm that this workspace was deleted, not moved or temporarily offline. Keep branch {}.",pretty(&dir),item.branch))?;
        self.check_access()?;
        if self.missing_registration(item)? != dir || item.target.try_exists().unwrap_or(true) {
            return Err("Registration changed");
        }
        git(&item.owner, &["worktree", "remove", "--", &target])?;
        Ok(Value::Null)
    }
    pub(super) fn act(&mut self, file: &Path, id: &str, kind: &str, v: &str, x: &str) -> R<Value> {
        let p = self.validated(id)?;
        let common = metadata(&p, &self.prefs.roots)?;
        match kind {
            "open" => {
                launch(&p, v)?;
                self.recent.insert(p, now());
            }
            "base" => {
                branch(&p, v)?;
                let r = format!("refs/heads/{v}");
                git(&p, &["show-ref", "--verify", &r])?;
                self.prefs.bases.insert(common, r);
                return self.save(file);
            }
            "fetch" => {
                let url = git(&p, &["remote", "get-url", "origin"])?;
                if !(url.starts_with("https://")
                    || url.starts_with("ssh://")
                    || url.starts_with("git@"))
                {
                    return Err("Only HTTPS and SSH origin remotes supported");
                }
                approve("Fetch origin and update local remote-tracking references?")?;
                self.check_access()?;
                git(
                    &p,
                    &["fetch", "--no-prune", "--no-recurse-submodules", "origin"],
                )?;
                self.prefs.fetched.insert(common, now());
                return self.save(file);
            }
            "apply" | "drop" => {
                if !valid_oid(v) {
                    return Err("Invalid stash");
                }
                let list = git(&p, &["stash", "list", "--format=%H"])?;
                let index = x.parse::<usize>().map_err(|_| "Invalid stash")?;
                if list.lines().nth(index) != Some(v) {
                    return Err("Stash changed");
                }
                approve(&format!("{kind} stash {index} ({v}) in {}?", pretty(&p)))?;
                self.check_access()?;
                if list != git(&p, &["stash", "list", "--format=%H"])? {
                    return Err("Stashes changed");
                }
                if kind == "drop" {
                    git(&p, &["stash", "drop", &format!("stash@{{{index}}}")])?;
                } else {
                    if !changes(&p, false)?.is_empty() {
                        return Err("Commit or stash existing changes first");
                    }
                    git(&p, &["stash", "apply", v]).map_err(|_| {
                        "Apply failed or conflicted. Stash retained. Inspect changes."
                    })?;
                }
            }
            _ => {
                branch(&p, v)?;
                match kind {
                    "create" => {
                        git(&p, &["branch", "--", v])?;
                    }
                    "rename" => {
                        branch(&p, x)?;
                        git(&p, &["branch", "-m", v, x])?;
                    }
                    "switch" => {
                        if !changes(&p, true)?.is_empty() {
                            return Err("Resolve changes and ignored files first");
                        }
                        git(&p, &["switch", "--no-guess", "--", v])?;
                    }
                    "delete" => {
                        let b = self
                            .prefs
                            .bases
                            .get(&common)
                            .ok_or("Choose a local base first")?;
                        let oid = safe_ref(&p, v, b)?;
                        approve(&format!(
                            "Delete local branch {v} at {oid} in {}?",
                            pretty(&p)
                        ))?;
                        self.check_access()?;
                        if safe_ref(&p, v, b)? != oid {
                            return Err("Branch changed");
                        }
                        git(&p, &["branch", "-d", "--", v])?;
                    }
                    "newTree" | "tree" => {
                        let parent = pick("Choose an approved parent directory")
                            .ok_or("Cancelled")?
                            .canonicalize()
                            .map_err(|_| "Unavailable")?;
                        if !allowed(&parent, &self.prefs.roots) {
                            return Err("Add this parent to approved locations first");
                        }
                        let dest = parent.join(v.replace('/', "-"));
                        if dest.parent() != Some(parent.as_path())
                            || dest.symlink_metadata().is_ok()
                        {
                            return Err("Destination exists or is invalid");
                        }
                        let target = pretty(&dest);
                        let grant = Grant::new(&parent, Scope::Folders)?;
                        let from = if kind == "newTree" {
                            inspection::commit(&p, x)?;
                            x.to_owned()
                        } else {
                            git(&p, &["rev-parse", "--verify", &format!("refs/heads/{v}")])?
                        };
                        let size = git(&p, &["ls-tree", "-rl", "-z", &from])?
                            .split_terminator('\0')
                            .filter_map(|line| {
                                line.split_once('\t')?
                                    .0
                                    .split_whitespace()
                                    .last()?
                                    .parse::<u64>()
                                    .ok()
                            })
                            .sum::<u64>();
                        approve(&format!("Create worktree at {target} for {v} from {from}? Approximately {size} tracked bytes. No local edits or installed dependencies will be copied."))?;
                        self.check_access()?;
                        if !grant.valid(&parent)
                            || self.validated(id)? != p
                            || !dest
                                .symlink_metadata()
                                .is_err_and(|e| e.kind() == std::io::ErrorKind::NotFound)
                        {
                            return Err("Destination changed");
                        }
                        if parent.canonicalize().ok().as_ref() != Some(&parent)
                            || dest.try_exists().unwrap_or(true)
                        {
                            return Err("Destination changed");
                        }
                        if kind == "newTree" {
                            if !valid_oid(x) {
                                return Err("Invalid starting commit");
                            }
                            git(&p, &["worktree", "add", "-b", v, "--", &target, x])?;
                            if dest.canonicalize().as_ref().ok() != Some(&dest)
                                || metadata(&dest, &self.prefs.roots)? != common
                            {
                                return Err("Inspect new worktree before continuing");
                            }
                            let key = self.key(&dest);
                            self.paths.insert(key.clone(), dest);
                            return Ok(json!(key));
                        } else {
                            if git(&p, &["rev-parse", "--verify", &format!("refs/heads/{v}")])?
                                != from
                            {
                                return Err("Branch changed");
                            }
                            git(&p, &["worktree", "add", "--", &target, v])?;
                        }
                    }
                    _ => return Err("Unsupported operation"),
                }
            }
        }
        Ok(Value::Null)
    }
    fn evaluate(&self, id: &str) -> R<Value> {
        let p = self.validated(id)?;
        let common = metadata(&p, &self.prefs.roots)?;
        if !p.join(".git").is_file() || self.prefs.roots.contains(&p) {
            return Err("Main or approved root protected");
        }
        let dir = p
            .join(git(&p, &["rev-parse", "--git-dir"])?)
            .canonicalize()
            .map_err(|_| "Missing metadata")?;
        if dir.parent() != Some(common.join("worktrees").as_path())
            || [
                "locked",
                "index.lock",
                "MERGE_HEAD",
                "CHERRY_PICK_HEAD",
                "rebase-merge",
                "rebase-apply",
                "sequencer",
            ]
            .iter()
            .any(|s| dir.join(s).exists())
        {
            return Err("Locked, active or invalid worktree");
        }
        let name = git(&p, &["symbolic-ref", "--short", "HEAD"]).map_err(|_| "Detached HEAD")?;
        let base = self
            .prefs
            .bases
            .get(&common)
            .ok_or("Choose a local base first")?;
        let oid = safe_ref(&p, &name, base)?;
        let last = git(&p, &["log", "-1", "--format=%ct"])?
            .parse::<u64>()
            .map_err(|_| "Unknown activity")?
            .max(*self.recent.get(&p).unwrap_or(&0));
        if now().saturating_sub(last)
            < u64::from(if self.prefs.days == 0 {
                30
            } else {
                self.prefs.days
            }) * 86400
        {
            return Err("Recently active");
        }
        if !changes(&p, true)?.is_empty() {
            return Err("Changes or ignored files present");
        }
        let mut scan = storage::Scan::default();
        let tree = scan.walk(&p, true, 0, &|_| {})?;
        if scan.errors > 0 || scan.nested || scan.links > 0 {
            return Err("Incomplete inspection");
        }
        let age = u64::from(if self.prefs.days == 0 {
            30
        } else {
            self.prefs.days
        }) * 86400;
        if scan.newest == 0 || now().saturating_sub(scan.newest) < age {
            return Err("Recent or uncertain filesystem activity");
        }
        if git(&p, &["ls-files", "-v", "-z"])?
            .split_terminator('\0')
            .any(|entry| !entry.starts_with("H "))
        {
            return Err("Protected index flags or conflicts");
        }
        let physical =
            storage::identity(&p, &p.symlink_metadata().map_err(|_| "Missing directory")?)
                .ok_or("Unknown directory identity")?;
        let index = git(&p, &["rev-parse", "HEAD"])?;
        if index != oid || !changes(&p, true)?.is_empty() {
            return Err("Workspace changed");
        }
        Ok(
            json!({"path":pretty(&p),"identity":physical,"metadata":pretty(&dir),"branch":name,"oid":oid,"bytes":tree["size"],"count":scan.count,"base":base,"last":scan.newest}),
        )
    }
    pub(super) fn preview(&mut self, ids: Vec<String>) -> R<Value> {
        let mut items = vec![];
        let mut blocked = vec![];
        for id in ids {
            match self.evaluate(&id) {
                Ok(info) => items.push((id, info)),
                Err(e) => blocked.push(json!([
                    self.paths
                        .get(&id)
                        .map(|p| pretty(p))
                        .unwrap_or_else(|| "Unavailable".into()),
                    e
                ])),
            }
        }
        let token = format!("{:?}", SystemTime::now());
        let result = json!({"token":token,"items":items.iter().map(|v|&v.1).collect::<Vec<_>>(),"blocked":blocked});
        self.preview = Some(Preview {
            items,
            token,
            time: Instant::now(),
        });
        Ok(result)
    }
    pub(super) fn confirm(&mut self, token: String) -> R<Value> {
        self.confirm_with(token, approve)
    }
    pub(super) fn confirm_with(&mut self, token: String, ask: impl Fn(&str) -> R<()>) -> R<Value> {
        let prev = self.preview.take().ok_or("Preview required")?;
        if token != prev.token || prev.time.elapsed().as_secs() > 120 {
            return Err("Preview expired");
        }
        let mut results = vec![];
        for (id, info) in prev.items {
            let result = (|| {
                let p = self.validated(&id)?;
                let common = metadata(&p, &self.prefs.roots)?;
                let other = self
                    .paths
                    .values()
                    .find(|v| {
                        **v != p && metadata(v, &self.prefs.roots).ok() == Some(common.clone())
                    })
                    .ok_or("Open main worktree first")?;
                let target = pretty(&p);
                self.check_access()?;
                ask(&format!("Remove {target} and its Git registration? Branch retained. Confirm no editor or agent is using it."))?;
                self.check_access()?;
                if prev.time.elapsed().as_secs() > 120 || self.evaluate(&id)? != info {
                    return Err("State changed");
                }
                git(other, &["worktree", "remove", "--", &target])?;
                Ok("Removed")
            })();
            results.push(format!(
                "{} — {}",
                info["path"].as_str().unwrap_or("Workspace"),
                result.unwrap_or_else(|e| e)
            ));
        }
        Ok(json!(results))
    }
}
