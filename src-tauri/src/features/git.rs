use serde_json::{json, Value};
use std::{
    io::Read,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::{Duration, Instant},
};
// Only the worker thread executing the current index/measurement job observes
// its cancellation. Foreground Git operations run independently.
thread_local! {
    static STOP: std::cell::RefCell<Option<super::Arc<super::AtomicBool>>> = const { std::cell::RefCell::new(None) };
}
pub(super) struct Cancellation;
impl Cancellation {
    pub fn enter(flag: super::Arc<super::AtomicBool>) -> Self {
        STOP.set(Some(flag));
        Self
    }
}
impl Drop for Cancellation {
    fn drop(&mut self) {
        STOP.set(None)
    }
}
fn cancelled() -> bool {
    STOP.with_borrow(|stop| {
        stop.as_ref()
            .is_some_and(|s| s.load(super::Ordering::Relaxed))
    })
}
pub type R<T> = Result<T, &'static str>;
pub fn cmd(program: &str) -> Command {
    let mut c = Command::new(program);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x08000000);
    }
    c
}
// Carry only the scalar line-ending preference into restricted Git calls.
// Honor repository overrides without enabling user configuration or includes.
fn line_endings() -> Option<&'static str> {
    static SETTING: std::sync::OnceLock<Option<&str>> = std::sync::OnceLock::new();
    *SETTING.get_or_init(|| {
        ["--global", "--system"].into_iter().find_map(|scope| {
            let mut c = cmd("git");
            for (key, _) in std::env::vars_os() {
                if key.to_string_lossy().starts_with("GIT_") {
                    c.env_remove(key);
                }
            }
            let output = c
                .args(["config", scope, "--no-includes", "--get", "core.autocrlf"])
                .output()
                .ok()?;
            match std::str::from_utf8(&output.stdout)
                .ok()?
                .trim()
                .to_ascii_lowercase()
                .as_str()
            {
                "true" | "yes" | "on" | "1" => Some("core.autocrlf=true"),
                "input" => Some("core.autocrlf=input"),
                "false" | "no" | "off" | "0" => Some("core.autocrlf=false"),
                _ => None,
            }
        })
    })
}
pub fn git(p: &Path, a: &[&str]) -> R<String> {
    git_status(p, a).map(|(out, _)| out)
}
pub(super) fn git_status(p: &Path, a: &[&str]) -> R<(String, bool)> {
    if cancelled() {
        return Err("Cancelled");
    }
    let network = a.first() == Some(&"fetch");
    let mut c = cmd("git");
    for (k, _) in std::env::vars_os() {
        if k.to_string_lossy().starts_with("GIT_") {
            c.env_remove(k);
        }
    }
    // A merge prediction may write objects. Keep them in a private disposable store.
    let _scratch = if a.first() == Some(&"merge-tree") {
        let tmp = tempfile::tempdir().map_err(|_| "Cannot isolate merge analysis")?;
        let objects = git(
            p,
            &[
                "rev-parse",
                "--path-format=absolute",
                "--git-path",
                "objects",
            ],
        )?;
        if objects.contains(if cfg!(windows) { ';' } else { ':' }) {
            return Err("Unsupported object directory");
        }
        c.env("GIT_OBJECT_DIRECTORY", tmp.path())
            .env("GIT_ALTERNATE_OBJECT_DIRECTORIES", objects);
        Some(tmp)
    } else {
        None
    };
    if !network {
        c.env("GIT_CONFIG_NOSYSTEM", "1").env(
            "GIT_CONFIG_GLOBAL",
            if cfg!(windows) { "NUL" } else { "/dev/null" },
        );
    }
    if matches!(
        a.first(),
        Some(&("diff" | "status" | "add" | "switch" | "worktree" | "stash"))
    ) {
        if let Some(setting) = line_endings() {
            if git(p, &["config", "--no-includes", "--get", "core.autocrlf"]).is_err() {
                c.args(["-c", setting]);
            }
        }
    }
    c.current_dir(p)
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_NO_LAZY_FETCH", "1")
        .env("GIT_ALLOW_PROTOCOL", if network { "https:ssh" } else { "" })
        .args([
            "--no-pager",
            "--no-replace-objects",
            "--no-optional-locks",
            "-c",
            "core.fsmonitor=false",
            "-c",
            "core.hooksPath=/dev/null",
            "-c",
            "maintenance.auto=false",
            "-c",
            "submodule.recurse=false",
            "-c",
            "core.untrackedCache=false",
            "-c",
            "fetch.recurseSubmodules=false",
        ])
        .args(a)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .stdout(Stdio::piped());
    let mut child = c
        .spawn()
        .map_err(|_| "Git unavailable. Check the installation and directory access.")?;
    let pipe = child.stdout.take().ok_or("No Git output")?;
    let reader = std::thread::spawn(move || {
        let mut buf = vec![];
        pipe.take(16_777_217).read_to_end(&mut buf).map(|_| buf)
    });
    let start = Instant::now();
    let status = loop {
        if let Ok(Some(s)) = child.try_wait() {
            break s;
        }
        if cancelled() || start.elapsed() > Duration::from_secs(if network { 120 } else { 30 }) {
            let _ = child.kill();
            let _ = child.wait();
            if cancelled() {
                return Err("Cancelled");
            }
            return Err("Git timed out. Refresh before retrying.");
        }
        std::thread::sleep(Duration::from_millis(12));
    };
    let out = reader
        .join()
        .map_err(|_| "Reader failed")?
        .map_err(|_| "Cannot read Git output")?;
    if out.len() > 16_777_216 {
        return Err("Git response exceeds safety limit");
    }
    if !(status.success() || a.first() == Some(&"merge-tree") && status.code() == Some(1)) {
        return Err(
            "Git declined this operation. Check access, configuration and workspace state.",
        );
    }
    String::from_utf8(out)
        .map(|v| {
            (
                v.trim_end_matches(['\r', '\n']).to_string(),
                status.success(),
            )
        })
        .map_err(|_| "Unsupported path encoding")
}
pub fn allowed(p: &Path, roots: &[PathBuf]) -> bool {
    p.is_absolute()
        && !p
            .components()
            .any(|c| matches!(c, std::path::Component::ParentDir))
        && roots
            .iter()
            .any(|root| p.starts_with(root) && root.canonicalize().is_ok_and(|x| x == *root))
}
fn approved_metadata_path(p: &Path, roots: &[PathBuf]) -> R<PathBuf> {
    let mut resolved = PathBuf::new();
    for c in p.components() {
        match c {
            std::path::Component::ParentDir => {
                if !resolved.pop() {
                    return Err("Invalid metadata path");
                }
            }
            std::path::Component::CurDir => {}
            c => resolved.push(c.as_os_str()),
        }
    }
    if !super::catalog::within(&resolved, roots) {
        return Err("Approval required");
    }
    if Path::new(&super::pretty(
        &resolved.canonicalize().map_err(|_| "Broken")?,
    )) != Path::new(&super::pretty(&resolved))
    {
        return Err("Linked Git metadata");
    }
    Ok(resolved)
}
fn read_control(path: &Path, limit: u64) -> R<String> {
    let meta = path
        .symlink_metadata()
        .map_err(|_| "Unreadable Git metadata")?;
    if !meta.is_file() || super::storage::link(&meta) || meta.len() > limit {
        return Err("Unsupported Git metadata");
    }
    let mut text = String::new();
    std::fs::File::open(path)
        .and_then(|f| f.take(limit + 1).read_to_string(&mut text))
        .map_err(|_| "Unreadable Git metadata")?;
    if text.len() as u64 > limit {
        return Err("Oversized Git metadata");
    }
    Ok(text)
}
pub fn metadata(p: &Path, roots: &[PathBuf]) -> R<PathBuf> {
    let dot = p.join(".git");
    if !allowed(p, roots)
        || dot
            .symlink_metadata()
            .is_ok_and(|m| super::storage::link(&m))
    {
        return Err("Approval required");
    }
    let dir = if dot.is_file() {
        let s = read_control(&dot, 32768)?;
        p.join(s.trim_end().strip_prefix("gitdir: ").ok_or("Broken")?)
    } else if dot.is_dir() {
        dot
    } else if p.join("HEAD").is_file() && p.join("objects").is_dir() {
        p.to_owned()
    } else {
        return Err("Orphaned");
    };
    let dir = approved_metadata_path(&dir, roots)?;
    let dir = dir.canonicalize().map_err(|_| "Broken")?;
    if !allowed(&dir, roots) {
        return Err("Approval required");
    }
    if dir
        .join("commondir")
        .symlink_metadata()
        .is_ok_and(|m| super::storage::link(&m))
    {
        return Err("Linked Git metadata");
    }
    let common = if dir.join("commondir").exists() {
        let rel = read_control(&dir.join("commondir"), 32768)?;
        approved_metadata_path(&dir.join(rel.trim_end()), roots)?
            .canonicalize()
            .map_err(|_| "Broken")?
    } else {
        dir.clone()
    };
    if !allowed(&common, roots) {
        return Err("Approval required");
    }
    for f in [
        common.join("config"),
        dir.join("config.worktree"),
        common.join("objects"),
        common.join("refs"),
        common.join("worktrees"),
        common.join("objects/info"),
        common.join("objects/pack"),
        common.join("info"),
        common.join("packed-refs"),
        dir.join("HEAD"),
        dir.join("index"),
    ] {
        if f.symlink_metadata().is_ok_and(|m| super::storage::link(&m)) {
            return Err("Linked Git metadata");
        }
    }
    for f in [common.join("config"), dir.join("config.worktree")] {
        if f.exists() {
            let config = read_control(&f, 1024 * 1024)?;
            if config.lines().any(|l| {
                let normalized = l.to_lowercase().trim_start().replace([' ', '\t'], "");
                let s = normalized.as_str();
                // Submodules use core.worktree to point back from .git/modules.
                // Accept only an exact round trip to this checkout.
                if s.starts_with("worktree=") {
                    let Some((_, value)) = l.split_once('=') else {
                        return true;
                    };
                    let value = value.trim();
                    if value.contains(['"', '\\']) || value.is_empty() || !p.join(".git").is_file()
                    {
                        return true;
                    }
                    let candidate = PathBuf::from(super::pretty(&dir)).join(value);
                    return approved_metadata_path(&candidate, roots)
                        .and_then(|v| v.canonicalize().map_err(|_| "Broken"))
                        .as_deref()
                        .ok()
                        != Some(p);
                }
                [
                    "[include",
                    "[filter",
                    "[merge\"",
                    "[merge.",
                    "[diff\"",
                    "[diff.",
                    "attributesfile",
                    "excludesfile",
                    "proxy",
                    "uploadpack",
                    "askpass",
                    "editor",
                    "external",
                    "helper",
                    "driver",
                    "textconv",
                    "gpgprogram",
                    "[credential",
                    "[url",
                    "[alias",
                    "sshcommand",
                    "hookspath",
                    "fsmonitor",
                    "[protocol",
                    "[remote\"ext",
                ]
                .iter()
                .any(|k| s.starts_with(k))
            }) {
                return Err("Custom Git configuration requires review");
            }
        }
    }
    if common.join("objects/info/alternates").exists()
        || common.join("objects/info/http-alternates").exists()
    {
        return Err("External object store");
    }
    Ok(common)
}
pub fn changes(p: &Path, ignored: bool) -> R<Vec<Value>> {
    let mut args = vec![
        "status",
        "--porcelain=v1",
        "-z",
        "--untracked-files=all",
        "--ignore-submodules=dirty",
    ];
    if ignored {
        args.push("--ignore-submodules=none");
        args.push("--ignored=matching")
    }
    let raw = git(p, &args)?;
    let mut entries = raw.split_terminator('\0');
    let mut result = vec![];
    while let Some(row) = entries.next() {
        let code = row.get(..2).ok_or("Invalid status")?;
        let old = if code.contains(['R', 'C']) {
            Some(entries.next().ok_or("Incomplete rename")?)
        } else {
            None
        };
        result.push(json!({"code":code,"file":row.get(3..).ok_or("Invalid status")?,"old":old}));
    }
    Ok(result)
}
pub fn distance(p: &Path, head: &str, base: &str) -> Option<[u64; 2]> {
    if base.is_empty() {
        return None;
    }
    let out = git(
        p,
        &[
            "rev-list",
            "--left-right",
            "--count",
            &format!("{head}...{base}"),
            "--",
        ],
    )
    .ok()?;
    let (a, b) = out.split_once('\t')?;
    Some([a.parse().ok()?, b.parse().ok()?])
}
pub fn branches(p: &Path, base: &str) -> R<Vec<Value>> {
    let raw = git(
        p,
        &[
            "for-each-ref",
            "--format=%(refname:strip=2)%09%(objectname)%09%(upstream)%09%(committerdate:unix)",
            "refs/heads/",
        ],
    )?;
    Ok(raw.lines().take_while(|_|!cancelled()).filter_map(|l|{
 let mut s=l.split('\t');let name=s.next()?;let oid=s.next()?;let up=s.next()?;let time=s.next()?;
 let count=git(p,&["rev-list","--count",oid,"--"]).ok().and_then(|s|s.parse::<u64>().ok());
 Some(json!({"count":count,"name":name,"oid":oid,"up":up,"time":time,"base":distance(p,oid,base),"tracking":distance(p,oid,up)}))
 }).collect())
}
pub fn history(p: &Path, page: u32, tip: Option<&str>, query: &str) -> R<Vec<Value>> {
    if query.len() > 300 {
        return Err("Search text too long");
    }
    if let Some(oid) = tip {
        super::inspection::commit(p, oid)?;
    }
    let skip = format!("--skip={}", u64::from(page) * 100);
    let grep = format!("--grep={query}");
    let mut args = vec![
        "log",
        "--topo-order",
        "--max-count=100",
        &skip,
        "--format=%H%x00%P%x00%at%x00%D%x00%an%x00%s",
    ];
    if !query.is_empty() {
        args.extend(["--fixed-strings", "--regexp-ignore-case", &grep])
    }
    args.extend([tip.unwrap_or("--all"), "--"]);
    let out = git(p, &args)?;
    Ok(out.lines().filter_map(|l|{let mut t=l.splitn(6,'\0');Some(json!({"id":t.next()?,"parents":t.next()?.split_whitespace().collect::<Vec<_>>(),"time":t.next()?,"refs":t.next()?,"author":t.next()?,"title":t.next()?}))}).collect())
}
