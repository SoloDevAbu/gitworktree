use super::*;
use std::time::Instant;

pub struct Trash {
    token: String,
    target: String,
    evidence: Value,
    created: Instant,
}

impl Workspace {
    fn generated(&self, target: &str) -> R<Value> {
        let (id, path) = self.targets.get(target).ok_or("Rescan storage first")?;
        let p = self.validated(id)?;
        let rel = path.strip_prefix(&p).map_err(|_| "Outside worktree")?;
        if rel.as_os_str().is_empty()
            || self.prefs.roots.iter().any(|r| r.starts_with(path))
            || path.canonicalize().as_ref().ok() != Some(path)
            || storage::category(path.file_name().and_then(|s| s.to_str()).unwrap_or("")).is_none()
            || path.ends_with("vendor")
        {
            return Err("Protected or moved directory");
        }
        let mut parent = p.clone();
        for part in rel.components() {
            parent.push(part);
            let meta = parent
                .symlink_metadata()
                .map_err(|_| "Directory unavailable")?;
            if !meta.is_dir()
                || storage::link(&meta)
                || !storage::same_volume(parent.parent().ok_or("Invalid directory")?, &meta)
                || parent.join(".git").symlink_metadata().is_ok()
                || (parent.join("HEAD").is_file() && parent.join("objects").is_dir())
            {
                return Err("Linked or nested project");
            }
        }
        let meta = path.symlink_metadata().map_err(|_| "Folder unavailable")?;
        let identity = storage::identity(path, &meta).ok_or("Cannot verify directory")?;
        let rel = rel.to_str().ok_or("Unsupported path")?;
        let spec = format!(":(literal){}", rel.replace(std::path::MAIN_SEPARATOR, "/"));
        if !git(
            &p,
            &[
                "ls-files",
                "--cached",
                "--others",
                "--exclude-standard",
                "-z",
                "--",
                &spec,
            ],
        )?
        .is_empty()
            || git(
                &p,
                &[
                    "check-ignore",
                    "-q",
                    "--",
                    &format!("./{}", rel.replace(std::path::MAIN_SEPARATOR, "/")),
                ],
            )
            .is_err()
        {
            return Err("Only fully ignored folders without tracked files are eligible");
        }
        let dir = p
            .join(git(&p, &["rev-parse", "--git-dir"])?)
            .canonicalize()
            .map_err(|_| "Git metadata missing")?;
        if !allowed(&dir, &self.prefs.roots)
            || [
                "locked",
                "index.lock",
                "MERGE_HEAD",
                "rebase-merge",
                "rebase-apply",
                "CHERRY_PICK_HEAD",
                "sequencer",
            ]
            .iter()
            .any(|f| dir.join(f).exists())
            || self
                .recent
                .get(&p)
                .is_some_and(|v| now().saturating_sub(*v) < 60)
        {
            return Err("Active or locked worktree");
        }
        let mut scan = storage::Scan::default();
        let tree = scan.walk(path, true, 0, &|_| {})?;
        if scan.nested
            || scan.errors > 0
            || scan.links > 0
            || scan.shared > 0
            || scan.newest == 0
            || now().saturating_sub(scan.newest) < 60
        {
            return Err("Recent writes, links, shared files or incomplete inspection");
        }
        let oid = git(&p, &["rev-parse", "--verify", "HEAD"])?;
        Ok(
            json!({"path":pretty(path),"bytes":tree["size"],"count":scan.count,"newest":scan.newest,"identity":identity,"oid":oid,"fingerprint":scan.fingerprint}),
        )
    }
    pub(super) fn trash_preview(&mut self, target: String) -> R<Value> {
        self.trash = None;
        let evidence = self.generated(&target)?;
        let token = self.key(Path::new(&format!("{:?}", SystemTime::now())));
        let result = json!({"token":token,"item":evidence});
        self.trash = Some(Trash {
            token,
            target,
            evidence,
            created: Instant::now(),
        });
        Ok(result)
    }
    pub(super) fn trash_confirm(&mut self, token: String) -> R<Value> {
        let review = self.trash.take().ok_or("Preview required")?;
        if review.token != token || review.created.elapsed().as_secs() > 120 {
            return Err("Preview expired");
        }
        let path = self
            .targets
            .get(&review.target)
            .ok_or("Rescan storage")?
            .1
            .clone();
        actions::approve(&format!("Move {} to system trash? Confirm builds, editors and agents are stopped. Emptying trash frees space.",pretty(&path)))?;
        self.check_access()?;
        if self.generated(&review.target)? != review.evidence
            || review.created.elapsed().as_secs() > 120
        {
            return Err("Folder changed. Review again.");
        }
        recycle(&path)?;
        self.targets.clear();
        Ok(Value::Null)
    }
}

#[cfg(windows)]
fn recycle(path: &Path) -> R<()> {
    use windows::{
        core::HSTRING,
        Win32::{System::Com::*, UI::Shell::*},
    };
    // Only the explicitly reviewed local item is queued. Never retry as a filesystem delete.
    unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED)
            .ok()
            .map_err(|_| "Recycle Bin unavailable")?;
        let result = (|| -> windows::core::Result<bool> {
            let item: IShellItem = SHCreateItemFromParsingName(&HSTRING::from(pretty(path)), None)?;
            let operation: IFileOperation =
                CoCreateInstance(&FileOperation, None, CLSCTX_INPROC_SERVER)?;
            operation.SetOperationFlags(
                FOFX_RECYCLEONDELETE
                    | FOFX_ADDUNDORECORD
                    | FOF_NO_CONNECTED_ELEMENTS
                    | FOF_NOERRORUI
                    | FOFX_EARLYFAILURE
                    | FOF_NORECURSEREPARSE,
            )?;
            operation.DeleteItem(&item, None)?;
            operation.PerformOperations()?;
            Ok(!operation.GetAnyOperationsAborted()?.as_bool())
        })();
        CoUninitialize();
        if !matches!(result, Ok(true)) || path.try_exists().unwrap_or(true) {
            return Err("Could not confirm recycling. Rescan storage.");
        }
    }
    Ok(())
}

#[cfg(target_os = "macos")]
fn recycle(path: &Path) -> R<()> {
    use objc2_foundation::{NSFileManager, NSString, NSURL};
    let name = NSString::from_str(path.to_str().ok_or("Invalid folder")?);
    let url = NSURL::fileURLWithPath(&name);
    NSFileManager::defaultManager()
        .trashItemAtURL_resultingItemURL_error(&url, None)
        .map_err(|_| "Trash unavailable")
}
