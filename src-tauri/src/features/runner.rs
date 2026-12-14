use super::*;
use std::{
    net::{TcpListener, TcpStream},
    process::{Child, Command, Stdio},
    time::{Duration, Instant},
};
#[cfg(windows)]
mod owned {
    use super::*;
    use std::os::windows::io::AsRawHandle;
    use windows_sys::Win32::{Foundation::CloseHandle, System::JobObjects::*};
    pub struct Job(isize);
    impl Drop for Job {
        fn drop(&mut self) {
            unsafe {
                CloseHandle(self.0 as _);
            }
        }
    }
    pub fn attach(child: &Child) -> R<Job> {
        // This handle is unique to this session and never inherited. Closing the
        // last handle terminates only the processes assigned to this job.
        unsafe {
            let h = CreateJobObjectW(std::ptr::null(), std::ptr::null());
            if h.is_null() {
                return Err("Cannot create preview job");
            }
            let job = Job(h as isize);
            let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
            limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
            if SetInformationJobObject(
                h,
                JobObjectExtendedLimitInformation,
                (&limits as *const JOBOBJECT_EXTENDED_LIMIT_INFORMATION).cast(),
                std::mem::size_of_val(&limits) as u32,
            ) == 0
                || AssignProcessToJobObject(h, child.as_raw_handle()) == 0
            {
                return Err("Cannot supervise this preview");
            }
            Ok(job)
        }
    }
}
pub struct Session {
    child: Child,
    port: u16,
    #[cfg(windows)]
    _job: owned::Job,
}
impl Drop for Session {
    fn drop(&mut self) {
        #[cfg(unix)]
        unsafe {
            libc::kill(-(self.child.id() as i32), libc::SIGKILL);
        }
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
fn node() -> R<PathBuf> {
    let path = std::env::var_os("PATH").ok_or("Install Node 24")?;
    std::env::split_paths(&path)
        .filter(|p| p.is_absolute())
        .map(|p| p.join(if cfg!(windows) { "node.exe" } else { "node" }))
        .find(|p| p.is_file())
        .and_then(|p| p.canonicalize().ok())
        .ok_or("Install Node 24 and restart Worktree")
}
#[derive(PartialEq)]
struct Plan {
    exe: PathBuf,
    args: Vec<String>,
    fingerprint: String,
}
fn plan(root: &Path, port: u16) -> R<Plan> {
    let exe = node()?;
    let mut args = vec![];
    let mut fingerprint = versions::identity(root)?;
    if port == 0 {
        let check = root.join("worktree.test.mjs");
        if !check.is_file()
            || check.canonicalize().as_ref().ok() != Some(&check)
            || git(
                root,
                &["ls-files", "--error-unmatch", "--", "worktree.test.mjs"],
            )
            .is_err()
        {
            return Err(
                "Add a tracked worktree.test.mjs at the project root before running checks",
            );
        }
        args.extend(["--test".into(), "worktree.test.mjs".into()])
    } else {
        let vite = root.join("node_modules/vite/bin/vite.js");
        let next = root.join("node_modules/next/dist/bin/next");
        let (script, flags) = if vite.is_file() {
            (vite, vec!["--host", "127.0.0.1", "--strictPort", "--port"])
        } else {
            (next, vec!["dev", "--hostname", "127.0.0.1", "--port"])
        };
        let script = script
            .canonicalize()
            .map_err(|_| "Install Vite or Next dependencies in this copy first")?;
        if !script.starts_with(root) || !script.is_file() {
            return Err("Dependency resolves outside this checkout");
        }
        fingerprint.push_str(&license::hash(
            &fs::read(&script).map_err(|_| "Cannot inspect preview entry")?,
        ));
        args.push(pretty(&script));
        args.extend(flags.into_iter().map(String::from));
        args.push(port.to_string());
    }
    Ok(Plan {
        exe,
        args,
        fingerprint,
    })
}
fn spawn(root: &Path, p: &Plan, port: u16) -> R<Session> {
    let mut command = Command::new(&p.exe);
    command
        .current_dir(root)
        .args(&p.args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .env_remove("NODE_OPTIONS")
        .env_remove("NODE_PATH")
        .env("NEXT_TELEMETRY_DISABLED", "1")
        .env("BROWSER", "none");
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x08000000);
    }
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        command.process_group(0);
    }
    let child = command.spawn().map_err(|_| "Could not launch Node")?;
    #[cfg(windows)]
    let mut child = child;
    #[cfg(windows)]
    let job = owned::attach(&child).inspect_err(|_| {
        let _ = child.kill();
        let _ = child.wait();
    })?;
    Ok(Session {
        child,
        port,
        #[cfg(windows)]
        _job: job,
    })
}
fn ready(port: u16) -> bool {
    TcpStream::connect_timeout(&([127, 0, 0, 1], port).into(), Duration::from_millis(150)).is_ok()
}
fn url(port: u16, route: &str) -> R<String> {
    if !route.starts_with('/')
        || route.starts_with("//")
        || route.len() > 300
        || !route
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"/._~-".contains(&c))
    {
        return Err("Enter a relative route like /checkout");
    }
    Ok(format!("http://127.0.0.1:{port}{route}"))
}
impl Workspace {
    pub fn runner(&mut self, id: &str, action: &str, route: &str) -> R<Value> {
        self.run_with(id, action, route, actions::approve)
    }
    pub fn run_with(
        &mut self,
        id: &str,
        action: &str,
        route: &str,
        ask: impl Fn(&str) -> R<()>,
    ) -> R<Value> {
        if action == "stop" {
            self.sessions.remove(id);
            return Ok(Value::Null);
        }
        let root = self.validated(id)?;
        if action == "test" {
            self.passed.remove(id);
        }
        if action == "start" || action == "test" {
            let test = action == "test";
            if !test && (self.sessions.len() >= 3 || self.sessions.contains_key(id)) {
                return Err("Stop a preview before starting another");
            }
            let listener = if test {
                None
            } else {
                Some(TcpListener::bind(("127.0.0.1", 0)).map_err(|_| "No local port available")?)
            };
            let port = listener
                .as_ref()
                .and_then(|l| l.local_addr().ok())
                .map_or(0, |a| a.port());
            if !test && port == 0 {
                return Err("Port unavailable");
            }
            let p = plan(&root, port)?;
            let review = versions::digest(&self.capture(id, &[])?.0)?;
            ask(&format!("Run trusted project code? It can access your files, environment and network. A worktree is not a sandbox.\nFolder: {}\nExecutable: {}\nArguments: {:?}",pretty(&root),pretty(&p.exe),p.args))?;
            if self.validated(id)? != root
                || p != plan(&root, port)?
                || review != versions::digest(&self.capture(id, &[])?.0)?
            {
                return Err("Launch details changed. Review again.");
            }
            self.check_access()?;
            drop(listener);
            let mut session = spawn(&root, &p, port)?;
            if test {
                let started = Instant::now();
                loop {
                    self.check_access()?;
                    if let Some(status) = session
                        .child
                        .try_wait()
                        .map_err(|_| "Cannot inspect test")?
                    {
                        let unchanged = review == versions::digest(&self.capture(id, &[])?.0)?;
                        if status.success() && unchanged {
                            self.passed.insert(id.into(), review);
                        } else {
                            self.passed.remove(id);
                        }
                        return Ok(
                            json!({"status":if !unchanged{"Stale"}else if status.success(){"Passed"}else{"Failed"}}),
                        );
                    }
                    if started.elapsed() > Duration::from_secs(90) {
                        return Err("Tests timed out");
                    }
                    std::thread::sleep(Duration::from_millis(100))
                }
            }
            self.sessions.insert(id.into(), session);
        }
        if !matches!(action, "start" | "status" | "open") {
            return Err("Unknown preview action");
        }
        let Some(s) = self.sessions.get_mut(id) else {
            return Ok(json!({"status":"Stopped"}));
        };
        if s.child
            .try_wait()
            .map_err(|_| "Cannot inspect server")?
            .is_some()
        {
            self.sessions.remove(id);
            return Err("Server exited. Check dependencies, configuration and available ports.");
        }
        let is_ready = ready(s.port);
        if action == "open" {
            if !is_ready {
                return Err("Server is still starting");
            }
            let address = url(s.port, route)?;
            #[cfg(windows)]
            let mut browser = cmd("explorer.exe");
            #[cfg(unix)]
            let mut browser = cmd("/usr/bin/open");
            browser
                .arg(address)
                .spawn()
                .map_err(|_| "Cannot open browser")?;
        }
        Ok(json!({"port":s.port,"status":if is_ready{"Listening"}else{"Starting"}}))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn three_servers_are_separate_and_stop() {
        let t = tempfile::tempdir().unwrap();
        let root = t.path().canonicalize().unwrap();
        assert!(plan(&root, 8000).is_err());
        let bin = root.join("node_modules/vite/bin");
        fs::create_dir_all(&bin).unwrap();
        fs::write(bin.join("vite.js"),"require('node:http').createServer((_,r)=>r.end('ok')).listen(+process.argv.at(-1),'127.0.0.1')").unwrap();
        let mut sessions = vec![];
        for _ in 0..3 {
            let port = TcpListener::bind(("127.0.0.1", 0))
                .unwrap()
                .local_addr()
                .unwrap()
                .port();
            sessions.push(spawn(&root, &plan(&root, port).unwrap(), port).unwrap());
            for _ in 0..100 {
                if ready(port) {
                    break;
                }
                std::thread::sleep(Duration::from_millis(100))
            }
            assert!(ready(port));
            assert!(TcpListener::bind(("127.0.0.1", port)).is_err());
            assert!(url(port, "/checkout").unwrap().ends_with("/checkout"));
        }
        let port = sessions[0].port;
        drop(sessions.remove(0));
        assert!(!ready(port) && ready(sessions[0].port) && ready(sessions[1].port));
        for r in ["//other", "http://remote", "/\\x", "/x?password=1"] {
            assert!(url(3000, r).is_err())
        }
    }
}
