use super::*;
use versions::{digest, identity, Vault};
const STALE: &str = "Review again. A checkout, branch, draft or check changed.";
#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Operation {
    Review {
        id: String,
        other: String,
    },
    Rehearse {
        id: String,
        other: String,
        name: String,
        left: String,
        right: String,
    },
    Inspect {
        id: String,
    },
    Resolve {
        id: String,
        path: String,
        side: String,
        token: String,
    },
    Commit {
        id: String,
        message: String,
        token: String,
    },
    Apply {
        id: String,
        target: String,
        source: String,
        token: String,
    },
}
#[derive(Serialize, Deserialize, Clone, PartialEq)]
pub struct Draft {
    pub left: String,
    pub right: String,
    pub target: String,
    pub source: String,
    pub branch: String,
    pub result: Option<String>,
}
fn head(p: &Path) -> R<String> {
    let oid = git(p, &["rev-parse", "HEAD"])?;
    if !valid_oid(&oid) {
        return Err(STALE);
    }
    Ok(oid)
}
fn branch(p: &Path) -> R<String> {
    git(p, &["symbolic-ref", "--short", "HEAD"])
}
fn clean(p: &Path) -> R<()> {
    if !changes(p, true)?.is_empty() {
        return Err("A clean checkout without ignored files is required");
    }
    Ok(())
}
fn path(dir: &Path, p: &Path) -> R<PathBuf> {
    Ok(dir.join(format!("draft-{}.json", identity(p)?)))
}
fn save(dir: &Path, p: &Path, d: &Draft) -> R<()> {
    license::atomic(
        &path(dir, p)?,
        &serde_json::to_vec(d).map_err(|_| license::IO)?,
    )
}
fn load(dir: &Path, p: &Path) -> R<Draft> {
    let d: Draft = serde_json::from_slice(
        &versions::bounded(&path(dir, p)?, 16384)
            .map_err(|_| "Select a registered Merge Studio draft")?,
    )
    .map_err(|_| STALE)?;
    if !p.join(".git").is_file()
        || branch(p)? != d.branch
        || head(p)? != *d.result.as_ref().unwrap_or(&d.left)
        || !valid_oid(&d.left)
        || !valid_oid(&d.right)
    {
        return Err(STALE);
    }
    if let Some(result) = &d.result {
        if git(p, &["show", "--no-patch", "--format=%P", result])?
            != format!("{} {}", d.left, d.right)
        {
            return Err(STALE);
        }
    } else if git(p, &["rev-parse", "--verify", "MERGE_HEAD"])? != d.right {
        return Err(STALE);
    }
    Ok(d)
}
pub fn merge(dir: &Path, p: &Path, d: &Draft) -> R<()> {
    clean(p)?;
    if head(p)? != d.left || branch(p)? != d.branch || !p.join(".git").is_file() {
        return Err(STALE);
    }
    save(dir, p, d)?;
    let result = git(
        p,
        &[
            "merge",
            "--no-commit",
            "--no-ff",
            "--no-edit",
            "--no-autostash",
            "--no-verify-signatures",
            &d.right,
        ],
    );
    if result.is_err() && git(p, &["ls-files", "-u"])?.is_empty() {
        return Err("Git could not rehearse. The draft branch remains available.");
    }
    load(dir, p)?;
    Ok(())
}
fn text(p: &Path, oid: &str) -> R<String> {
    if !valid_oid(oid) {
        return Err(STALE);
    }
    let v = git(p, &["cat-file", "blob", oid])?;
    if v.len() > 128 * 1024 || v.contains('\0') {
        return Err("Manual review required");
    }
    Ok(v)
}
fn conflict(p: &Path, rel: &str) -> R<Value> {
    if !versions::safe(rel) {
        return Err(STALE);
    }
    let mut sides = vec![];
    for stage in 1..=3 {
        let oid = git(p, &["rev-parse", "--verify", &format!(":{stage}:{rel}")])?;
        sides.push(text(p, &oid)?);
    }
    let bytes = versions::bounded(&p.join(rel), 128 * 1024)?;
    let current = String::from_utf8(bytes).map_err(|_| STALE)?;
    if current.contains('\0') {
        return Err(STALE);
    }
    Ok(json!({"sides":sides,"current":current,"hash":license::hash(current.as_bytes())}))
}
fn inspect(p: &Path, d: &Draft) -> R<Value> {
    let entries = changes(p, false)?;
    let mut conflicts = vec![];
    for f in &entries {
        let code = f["code"].as_str().ok_or(STALE)?;
        if code.contains('U') || code == "AA" || code == "DD" {
            let rel = f["file"].as_str().ok_or(STALE)?;
            let content = if code == "UU" {
                conflict(p, rel).ok()
            } else {
                None
            };
            conflicts.push(json!({"path":rel,"content":content}))
        }
    }
    let patch = git(
        p,
        &["diff", "--no-ext-diff", "--no-textconv", &d.left, "--"],
    )?;
    let index = git(p, &["ls-files", "--stage", "-z"])?;
    let token = license::hash(
        &serde_json::to_vec(&(d, &entries, &conflicts, &patch, index)).map_err(|_| STALE)?,
    );
    Ok(
        json!({"draft":d,"changes":entries,"conflicts":conflicts,"patch":patch.chars().take(200000).collect::<String>(),"token":token}),
    )
}
impl Workspace {
    fn related(&self, id: &str, other: &str) -> R<(PathBuf, PathBuf)> {
        let p = self.validated(id)?;
        let q = self.validated(other)?;
        if p == q || metadata(&p, &self.prefs.roots)? != metadata(&q, &self.prefs.roots)? {
            return Err("Choose different worktrees of the same project");
        }
        Ok((p, q))
    }
    pub fn studio(
        &mut self,
        file: &Path,
        dir: &Path,
        op: Operation,
        ask: impl Fn(&str) -> R<()>,
    ) -> R<Value> {
        use Operation::*;
        self.check_access()?;
        let resolved = license::private(dir)?;
        let dir = resolved.as_path();
        match op {
            Review { id, other } => {
                let (p, q) = self.related(&id, &other)?;
                let (left, right) = (head(&p)?, head(&q)?);
                let base = git(&p, &["merge-base", "--all", &left, &right])?;
                if !valid_oid(&base) {
                    return Err("A single common base is required");
                }
                let files = git(
                    &p,
                    &[
                        "diff",
                        "--no-ext-diff",
                        "--no-textconv",
                        "--stat",
                        &base,
                        &right,
                        "--",
                    ],
                )?;
                Ok(
                    json!({"base":base,"left":left,"right":right,"files":files,"prediction":inspection::prediction(&p,&left,&right),"targetEdits":changes(&p,false)?,"sourceEdits":changes(&q,false)?}),
                )
            }
            Rehearse {
                id,
                other,
                name,
                left,
                right,
            } => {
                let (p, q) = self.related(&id, &other)?;
                if head(&p)? != left
                    || head(&q)? != right
                    || name.is_empty()
                    || !valid_oid(&git(&p, &["merge-base", "--all", &left, &right])?)
                    || distance(&p, &right, &left).is_none_or(|v| v[0] == 0)
                {
                    return Err("Review new source commits first");
                }
                let branch = format!("combined/{name}");
                let d = Draft {
                    target: branch_name(&p)?,
                    source: branch_name(&q)?,
                    branch: branch.clone(),
                    left: left.clone(),
                    right: right.clone(),
                    result: None,
                };
                let key = self.act(file, &id, "newTree", &branch, &left)?;
                let draft = self.validated(key.as_str().ok_or(STALE)?)?;
                self.check_access()?;
                if head(&self.validated(&id)?)? != left || head(&self.validated(&other)?)? != right
                {
                    return Err(STALE);
                }
                merge(dir, &draft, &d)?;
                Ok(key)
            }
            Inspect { id } => {
                let p = self.validated(&id)?;
                let d = load(dir, &p)?;
                let mut info = inspect(&p, &d)?;
                info["check"] = json!(match self.passed.get(&id) {
                    Some(previous)
                        if self
                            .capture(&id, &[])
                            .and_then(|(s, _)| digest(&s))
                            .as_ref()
                            .ok()
                            == Some(previous) =>
                        "Passed",
                    Some(_) => "Stale",
                    None => "No passing check",
                });
                Ok(info)
            }
            Resolve {
                id,
                path,
                side,
                token,
            } => {
                let p = self.validated(&id)?;
                let d = load(dir, &p)?;
                if d.result.is_some()
                    || !matches!(side.as_str(), "ours" | "theirs" | "edited")
                    || !versions::safe(&path)
                {
                    return Err(STALE);
                }
                let verify = || -> R<()> {
                    self.check_access()?;
                    if self.validated(&id)? != p
                        || load(dir, &p)? != d
                        || inspect(&p, &d)?["token"] != token
                        || !changes(&p, false)?
                            .iter()
                            .any(|v| v["code"] == "UU" && v["file"] == path)
                    {
                        return Err(STALE);
                    }
                    let content = conflict(&p, &path)?;
                    if side == "edited"
                        && content["current"]
                            .as_str()
                            .is_none_or(|v| v.contains("<<<<<<<") || v.contains(">>>>>>>"))
                    {
                        return Err("Resolve the conflict markers first");
                    }
                    Ok(())
                };
                verify()?;
                ask(&format!("Use {side} for {path} in {} and stage it? Choosing a side replaces the current draft file.",pretty(&p)))?;
                verify()?;
                if side != "edited" {
                    git(
                        &p,
                        &[
                            "--literal-pathspecs",
                            "checkout",
                            &format!("--{side}"),
                            "--",
                            &path,
                        ],
                    )?;
                }
                git(&p, &["--literal-pathspecs", "add", "--", &path])?;
                Ok(Value::Null)
            }
            Commit { id, message, token } => {
                let p = self.validated(&id)?;
                let mut d = load(dir, &p)?;
                if d.result.is_some()
                    || message.trim().is_empty()
                    || message.len() > 256
                    || message.chars().any(char::is_control)
                {
                    return Err("Enter a short commit message");
                }
                let verify = || -> R<()> {
                    self.check_access()?;
                    if self.validated(&id)? != p
                        || load(dir, &p)? != d
                        || inspect(&p, &d)?["token"] != token
                        || !git(&p, &["ls-files", "-u"])?.is_empty()
                        || changes(&p, false)?
                            .iter()
                            .any(|v| v["code"].as_str().is_none_or(|c| !c.ends_with(' ')))
                    {
                        return Err("Reinspect the draft and resolve or stage all edits first");
                    }
                    Ok(())
                };
                verify()?;
                ask(&format!(
                    "Commit the reviewed staged changes in {} to {}?\nParents {} and {}\n{message}",
                    pretty(&p),
                    d.branch,
                    d.left,
                    d.right
                ))?;
                verify()?;
                git(&p, &["commit", "--no-gpg-sign", "-m", &message])?;
                d.result = Some(head(&p)?);
                save(dir, &p, &d)?;
                Ok(json!(d.result))
            }
            Apply {
                id,
                target,
                source,
                token,
            } => {
                let (draft, p) = self.related(&id, &target)?;
                let (_, q) = self.related(&target, &source)?;
                let d = load(dir, &draft)?;
                let result = d.result.as_ref().ok_or("Save the combined version first")?;
                let verify = || -> R<()> {
                    self.check_access()?;
                    if self.related(&id, &target)? != (draft.clone(), p.clone())
                        || self.validated(&source)? != q
                        || load(dir, &draft)? != d
                        || inspect(&draft, &d)?["token"] != token
                        || head(&p)? != d.left
                        || branch(&p)? != d.target
                        || head(&q)? != d.right
                        || branch(&q)? != d.source
                        || self.passed.get(&id) != Some(&digest(&self.capture(&id, &[])?.0)?)
                    {
                        return Err(STALE);
                    }
                    clean(&p)?;
                    clean(&draft)?;
                    clean(&q)?;
                    self.check_access()
                };
                verify()?;
                let (before, b) = self.capture(&target, &[])?;
                if !before.excluded.is_empty() || !before.deleted.is_empty() {
                    return Err("Full recovery coverage required");
                }
                let vault = Vault::open(dir)?;
                ask(&format!("Save a recovery copy and fast-forward {} in {} from {} to {result}? Undo creates a separate copy. No push.",d.target,pretty(&p),d.left))?;
                verify()?;
                if self.capture(&target, &[])?.0 != before {
                    return Err(STALE);
                }
                let recovery =
                    vault.publish(before, &b, format!("Before apply · {}", d.target), 512)?;
                vault.blobs(&vault.load(&recovery)?.snapshot)?;
                verify()?;
                git(&p, &["merge", "--ff-only", "--no-autostash", result])?;
                Ok(json!(recovery))
            }
        }
    }
}
fn branch_name(p: &Path) -> R<String> {
    branch(p).map_err(|_| "Choose two named branches")
}
