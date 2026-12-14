use super::*;
#[test]
fn studio_conflict_choice_is_local_and_reviewed() {
    use studio::Operation::*;
    let (_tmp, mut w, p) = fixture();
    let root = p.parent().unwrap();
    git(&p, &["worktree", "add", "-b", "alternative", "../right"]).unwrap();
    let q = root.join("right");
    for (dir, text) in [(&p, "left"), (&q, "right")] {
        fs::write(dir.join("one"), text).unwrap();
        git(dir, &["commit", "-am", text]).unwrap();
    }
    git(
        &p,
        &["worktree", "add", "-b", "combined/conflict", "../draft"],
    )
    .unwrap();
    let d = root.join("draft");
    w.paths.insert("d".into(), d.clone());
    studio::merge(
        root,
        &d,
        &studio::Draft {
            target: "main".into(),
            source: "alternative".into(),
            left: git(&p, &["rev-parse", "HEAD"]).unwrap(),
            right: git(&q, &["rev-parse", "HEAD"]).unwrap(),
            branch: "combined/conflict".into(),
            result: None,
        },
    )
    .unwrap();
    let info = w
        .studio(root, root, Inspect { id: "d".into() }, |_| Ok(()))
        .unwrap();
    assert_eq!(
        info["conflicts"][0]["content"]["sides"],
        json!(["base", "left", "right"])
    );
    let resolve = || Resolve {
        id: "d".into(),
        path: "one".into(),
        side: "theirs".into(),
        token: info["token"].as_str().unwrap().into(),
    };
    assert!(w
        .studio(root, root, resolve(), |_| Err("Cancelled"))
        .is_err());
    w.studio(root, root, resolve(), |_| Ok(())).unwrap();
    assert_eq!(fs::read(d.join("one")).unwrap(), b"right");
    assert_eq!(fs::read(p.join("one")).unwrap(), b"left");
    assert!(git(&d, &["ls-files", "-u"]).unwrap().is_empty());
}
#[test]
fn studio_rehearsal_and_checked_fast_forward() {
    use studio::Operation::*;
    let (_temp, mut w, p) = fixture();
    let root = p.parent().unwrap();
    fs::write(
        p.join("worktree.test.mjs"),
        "import assert from 'node:assert';assert.ok(true)",
    )
    .unwrap();
    git(&p, &["add", "worktree.test.mjs"]).unwrap();
    git(&p, &["commit", "-m", "test"]).unwrap();
    git(&p, &["worktree", "add", "-b", "design", "../design"]).unwrap();
    let q = root.join("design");
    fs::write(q.join("design"), "red").unwrap();
    git(&q, &["add", "design"]).unwrap();
    git(&q, &["commit", "-m", "red"]).unwrap();
    git(&p, &["worktree", "add", "-b", "combined/demo", "../draft"]).unwrap();
    let draft = root.join("draft");
    for (id, path) in [("draft", &draft), ("main", &p), ("source", &q)] {
        w.paths.insert(id.into(), path.clone());
    }
    let left = git(&p, &["rev-parse", "HEAD"]).unwrap();
    let right = git(&q, &["rev-parse", "HEAD"]).unwrap();
    studio::merge(
        root,
        &draft,
        &studio::Draft {
            target: "main".into(),
            source: "design".into(),
            left: left.clone(),
            right,
            branch: "combined/demo".into(),
            result: None,
        },
    )
    .unwrap();
    let inspect = |w: &mut Workspace| {
        w.studio(root, root, Inspect { id: "draft".into() }, |_| Ok(()))
            .unwrap()["token"]
            .as_str()
            .unwrap()
            .to_owned()
    };
    let token = inspect(&mut w);
    w.studio(
        root,
        root,
        Commit {
            id: "draft".into(),
            message: "Combine".into(),
            token,
        },
        |_| Ok(()),
    )
    .unwrap();
    let token = inspect(&mut w);
    let apply = || Apply {
        id: "draft".into(),
        target: "main".into(),
        source: "source".into(),
        token: token.clone(),
    };
    assert!(w.studio(root, root, apply(), |_| Ok(())).is_err());
    let test = draft.join("worktree.test.mjs");
    let valid = fs::read(&test).unwrap();
    fs::write(&test, "throw new Error('failed checkout')").unwrap();
    assert_eq!(
        w.run_with("draft", "test", "/", |_| Ok(())).unwrap()["status"],
        "Failed"
    );
    fs::write(&test, valid).unwrap();
    assert!(w.studio(root, root, apply(), |_| Ok(())).is_err());
    assert_eq!(
        w.run_with("draft", "test", "/", |_| Ok(())).unwrap()["status"],
        "Passed"
    );
    assert!(w
        .studio(root, root, apply(), |_| {
            fs::write(p.join("late"), "stop").unwrap();
            Ok(())
        })
        .is_err());
    assert_eq!(git(&p, &["rev-parse", "HEAD"]).unwrap(), left);
    fs::remove_file(p.join("late")).unwrap();
    let recovery = w.studio(root, root, apply(), |_| Ok(())).unwrap();
    let vault = versions::Vault::open(root).unwrap();
    let save = vault.load(recovery.as_str().unwrap()).unwrap();
    assert_eq!(save.snapshot.base, left);
    assert!(!save.snapshot.files.contains_key("design"));
    assert_eq!(fs::read(p.join("design")).unwrap(), b"red");
}
#[test]
fn selective_recovery_preserves_git_and_survives_source_loss() {
    let (t, mut w, p) = fixture();
    w.paths.insert("repo".into(), p.clone());
    let vault = versions::Vault::open(t.path()).unwrap();
    fs::write(p.join("one"), "discount").unwrap();
    git(&p, &["add", "one"]).unwrap();
    fs::write(p.join("one"), "discount + working edit").unwrap();
    fs::write(p.join(".env"), "private").unwrap();
    fs::write(p.join("ü.bin"), [0, 255]).unwrap();
    let index = fs::read(p.join(".git/index")).unwrap();
    let refs = git(&p, &["show-ref"]).unwrap();
    let (s, b) = w.capture("repo", &["ü.bin".into(), ".env".into()]).unwrap();
    assert!(!s.files.contains_key(".env"));
    let key = vault.publish(s, &b, "known good".into(), 128).unwrap();
    drop(vault);
    fs::write(p.join("one"), "redesign").unwrap();
    fs::remove_file(p.join("ü.bin")).unwrap();
    let vault = versions::Vault::open(t.path()).unwrap();
    let saved = vault.load(&key).unwrap().snapshot;
    let (mut draft, mut blobs) = w.capture("repo", &[]).unwrap();
    versions::combine(&mut draft, &saved, &["ü.bin".into()]).unwrap();
    blobs.extend(vault.blobs(&saved).unwrap());
    let out = p.with_file_name("recovery");
    fs::create_dir(&out).unwrap();
    let grant = Grant::new(&out, Scope::Folders).unwrap();
    versions::write_copy(&out, &grant, &draft, &blobs).unwrap();
    assert_eq!(fs::read(out.join("ü.bin")).unwrap(), [0, 255]);
    assert_eq!(fs::read(out.join("one")).unwrap(), b"redesign");
    assert!(!p.join("ü.bin").exists());
    assert_eq!(fs::read(p.join(".git/index")).unwrap(), index);
    assert_eq!(git(&p, &["show-ref"]).unwrap(), refs);
    assert!(versions::write_copy(&out, &grant, &draft, &blobs).is_err());
    fs::rename(&p, p.with_file_name("gone")).unwrap();
    w.lock();
    let out = p.with_file_name("export");
    fs::create_dir(&out).unwrap();
    versions::write_copy(
        &out,
        &Grant::new(&out, Scope::Folders).unwrap(),
        &saved,
        &vault.blobs(&saved).unwrap(),
    )
    .unwrap();
    assert_eq!(
        fs::read(out.join("one")).unwrap(),
        b"discount + working edit"
    );
    fs::remove_file(t.path().join("versions-v1").join(&saved.files["one"].hash)).unwrap();
    assert!(vault.blobs(&saved).is_err());
    for bad in [
        "../p",
        "a/../../b",
        ".GiT/config",
        "x:stream",
        "a\\b",
        "node_modules/lib",
        ".env.local",
    ] {
        assert!(!versions::safe(bad))
    }
}
#[test]
fn locked_state_discards_workers_and_approvals() {
    let mut w = Workspace::default();
    assert_eq!(w.check_access(), Err(license::LOCKED));
    w.deadline = Some(now());
    assert_eq!(w.check_access(), Err(license::LOCKED));
    w.ticket = "stale".into();
    let worker = w.worker(2);
    w.lock();
    assert!(worker.job.unwrap().1.load(Ordering::Relaxed));
    assert!(w.ticket.is_empty() && !w.loaded && w.paths.is_empty());
    assert!(w.check_access().is_err());
}
#[test]
fn invalid_commands_and_changed_grants_fail_closed() {
    assert!(serde_json::from_value::<Request>(json!({"op":"shell"})).is_err());
    assert!(serde_json::from_value::<Prefs>(json!({"roots":42})).is_err());
    let (_tmp, mut w, p) = fixture();
    let grant = Grant::new(&p, Scope::Folders).unwrap();
    w.prefs.grants.insert(p.clone(), grant);
    w.paths.insert("repo".into(), p.clone());
    assert!(w.validated("repo").is_ok());
    assert!(w.act(&p, "repo", "create", "--help", "").is_err());
    fs::rename(&p, p.with_file_name("moved")).unwrap();
    fs::create_dir(&p).unwrap();
    assert!(!w.prefs.grants[&p].valid(&p));
    assert!(w.validated("repo").is_err());
}
#[test]
fn dirty_switch_and_reordered_stash_are_blocked() {
    let (_tmp, mut w, p) = fixture();
    w.paths.insert("repo".into(), p.clone());
    git(&p, &["branch", "topic"]).unwrap();
    fs::write(p.join("one"), "first").unwrap();
    assert!(w.act(&p, "repo", "switch", "topic", "").is_err());
    git(&p, &["stash", "push"]).unwrap();
    let old = git(&p, &["rev-parse", "refs/stash"]).unwrap();
    fs::write(p.join("one"), "second").unwrap();
    git(&p, &["stash", "push"]).unwrap();
    assert!(w.act(&p, "repo", "drop", &old, "0").is_err());
    assert_eq!(git(&p, &["stash", "list"]).unwrap().lines().count(), 2);
}
#[test]
fn confirmed_cleanup_rechecks_files_and_preserves_branch() {
    let (_temp, mut w, p) = fixture();
    let old = UNIX_EPOCH + std::time::Duration::from_secs(1600000000);
    let amended = cmd("git")
        .current_dir(&p)
        .env("GIT_COMMITTER_DATE", "2020-09-13T12:26:40Z")
        .args([
            "-c",
            "commit.gpgsign=false",
            "-c",
            "core.hooksPath=/dev/null",
            "commit",
            "--amend",
            "--no-edit",
            "--date=2020-09-13T12:26:40Z",
        ])
        .output()
        .unwrap();
    assert!(amended.status.success());
    git(&p, &["worktree", "add", "-b", "parallel", "../other tree"]).unwrap();
    git(
        &p,
        &[
            "config",
            "remote.origin.fetch",
            "+refs/heads/*:refs/remotes/origin/*",
        ],
    )
    .unwrap();
    git(&p, &["update-ref", "refs/remotes/origin/parallel", "HEAD"]).unwrap();
    git(
        &p,
        &["branch", "--set-upstream-to=origin/parallel", "parallel"],
    )
    .unwrap();
    let q = p.parent().unwrap().join("other tree");
    let file = q.join("one");
    let age = || {
        fs::File::options()
            .write(true)
            .open(&file)
            .unwrap()
            .set_modified(old)
            .unwrap()
    };
    age();
    w.prefs
        .bases
        .insert(p.join(".git"), "refs/heads/main".into());
    w.inventory();
    let id = w.key(&q);
    let review = w.preview(vec![id.clone()]).unwrap();
    assert_eq!(
        review["items"].as_array().unwrap().len(),
        1,
        "{}",
        review["blocked"][0][1]
    );
    let token = review["token"].as_str().unwrap().to_owned();
    let result = w
        .confirm_with(token.clone(), |_| {
            fs::write(&file, "late change").unwrap();
            Ok(())
        })
        .unwrap();
    assert!(!result[0].as_str().unwrap().ends_with("Removed"));
    assert_eq!(fs::read_to_string(&file).unwrap(), "late change");
    assert!(w.confirm_with(token, |_| Ok(())).is_err());
    fs::write(&file, "base").unwrap();
    age();
    let review = w.preview(vec![id]).unwrap();
    let token = review["token"].as_str().unwrap().to_owned();
    let result = w.confirm_with(token, |_| Ok(())).unwrap();
    assert!(result[0].as_str().unwrap().ends_with("Removed"));
    assert!(!q.exists());
    assert!(p.join("one").is_file());
    assert!(git(&p, &["show-ref", "--verify", "refs/heads/parallel"]).is_ok());
}
#[test]
fn ignored_files_and_staged_changes_are_distinct() {
    let (_tmp, _, p) = fixture();
    fs::write(p.join(".git/info/exclude"), ".env\n").unwrap();
    fs::write(p.join(".env"), "local").unwrap();
    assert!(changes(&p, false).unwrap().is_empty());
    assert_eq!(changes(&p, true).unwrap()[0]["code"], "!!");
    fs::write(p.join("one"), "stage").unwrap();
    git(&p, &["add", "one"]).unwrap();
    fs::write(p.join("one"), "different").unwrap();
    assert_eq!(changes(&p, false).unwrap()[0]["code"], "MM");
}
#[test]
fn unpublished_history_and_untrusted_config() {
    let (_tmp, w, p) = fixture();
    git(&p, &["update-ref", "refs/remotes/origin/main", "HEAD"]).unwrap();
    git(&p, &["commit", "--allow-empty", "-m", "local"]).unwrap();
    assert_eq!(
        distance(&p, "HEAD", "refs/remotes/origin/main"),
        Some([1, 0])
    );
    git(&p, &["config", "core.fsmonitor", "invalid-helper"]).unwrap();
    assert!(metadata(&p, &w.prefs.roots).is_err());
}
#[test]
fn rejected_worktree_link_does_not_grant_access() {
    let (_tmp, w, p) = fixture();
    let outside = tempfile::tempdir().unwrap();
    let pointer = outside.path().canonicalize().unwrap();
    let q = p.join("external");
    fs::create_dir(&q).unwrap();
    fs::write(q.join(".git"), format!("gitdir: {}", pointer.display())).unwrap();
    assert_eq!(metadata(&q, &w.prefs.roots), Err("Approval required"));
}
fn fixture() -> (tempfile::TempDir, Workspace, PathBuf) {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().canonicalize().unwrap();
    let repo = root.join("test repo ü");
    fs::create_dir(&repo).unwrap();
    git(&repo, &["init", "-b", "main"]).unwrap();
    git(&repo, &["config", "user.name", "Test"]).unwrap();
    git(&repo, &["config", "user.email", "test@example.invalid"]).unwrap();
    fs::write(repo.join("one"), "base").unwrap();
    git(&repo, &["add", "one"]).unwrap();
    git(&repo, &["commit", "-m", "base"]).unwrap();
    let mut ws = Workspace {
        deadline: Some(u64::MAX),
        ..Default::default()
    };
    ws.prefs.roots.push(root);
    (tmp, ws, repo)
}
#[test]
fn discovery_status_and_protection() {
    let (_tmp, mut w, p) = fixture();
    git(&p, &["worktree", "add", "-b", "parallel", "../other tree"]).unwrap();
    let q = p.parent().unwrap().join("other tree");
    let data = w.inventory();
    assert_eq!(data["groups"][0]["name"], "test repo ü");
    assert_eq!(data["groups"][0]["rows"][1]["name"], "other tree");
    assert_eq!(data["groups"].as_array().unwrap().len(), 1);
    assert_eq!(data["groups"][0]["rows"].as_array().unwrap().len(), 2);
    assert!(changes(&q, false).unwrap().is_empty());
    fs::write(q.join("one"), "changed").unwrap();
    fs::write(q.join("two"), "new").unwrap();
    assert_eq!(changes(&q, false).unwrap().len(), 2);
    assert!(w.preview(vec![w.key(&q), w.key(&p)]).unwrap()["items"]
        .as_array()
        .unwrap()
        .is_empty());
    assert!(w.confirm("invalid".to_string()).is_err());
    assert!(q.join("two").exists());
    assert!(w.validated("..").is_err());
    assert!(!allowed(
        p.parent().unwrap().parent().unwrap(),
        &w.prefs.roots
    ));
}
#[test]
fn ancestry_and_detachment() {
    let (_tmp, _, p) = fixture();
    git(&p, &["switch", "-c", "topic"]).unwrap();
    assert_eq!(distance(&p, "topic", "main"), Some([0, 0]));
    git(&p, &["commit", "--allow-empty", "-m", "topic"]).unwrap();
    git(&p, &["switch", "main"]).unwrap();
    git(&p, &["commit", "--allow-empty", "-m", "main"]).unwrap();
    assert_eq!(distance(&p, "topic", "main"), Some([1, 1]));
    git(&p, &["switch", "--detach"]).unwrap();
    assert!(git(&p, &["symbolic-ref", "HEAD"]).is_err());
    assert_eq!(distance(&p, "HEAD", "missing"), None);
}
#[test]
fn links_are_counted_once() {
    let dir = tempfile::tempdir().unwrap();
    let canonical = dir.path().canonicalize().unwrap();
    let p = canonical.as_path();
    fs::write(p.join("a"), [1; 64]).unwrap();
    fs::hard_link(p.join("a"), p.join("b")).unwrap();
    fs::write(p.join("c"), [1; 32]).unwrap();
    let mut scan = storage::Scan::default();
    assert_eq!(scan.walk(p, false, 0, &|_| {}).unwrap()["size"], 32);
    assert_eq!(scan.shared, 64);
    assert!(scan.walk(&p.join("missing"), false, 0, &|_| {}).is_err());
}

#[test]
fn thorough_discovery_with_overlaps_and_cancellation() {
    let (_tmp, mut w, p) = fixture();
    let nested = p.join("node_modules").join(".hidden");
    fs::create_dir_all(&nested).unwrap();
    git(&nested, &["init", "-b", "main"]).unwrap();
    w.prefs.roots.push(p.clone());
    assert_eq!(w.inventory()["groups"].as_array().unwrap().len(), 2);
    let stop = AtomicBool::new(true);
    assert!(catalog::Walk::new(vec![p.clone()]).next(&stop).is_none());
    let grant = Grant::new(&p, Scope::Folders).unwrap();
    assert!(grant.valid(&p));
    assert!(!grant.valid(&nested));
    assert!(!catalog::within(&p.join("../other"), &[p]));
}

#[test]
fn predicts_conflicts_without_changing_checkout() {
    let (_tmp, mut w, p) = fixture();
    git(&p, &["worktree", "add", "-b", "parallel", "../other"]).unwrap();
    let q = p.parent().unwrap().join("other");
    for (dir, text) in [(&p, "main version"), (&q, "other version")] {
        fs::write(dir.join("one"), text).unwrap();
        git(dir, &["commit", "-am", text]).unwrap();
    }
    let oid = git(&p, &["rev-parse", "HEAD"]).unwrap();
    let other = git(&q, &["rev-parse", "HEAD"]).unwrap();
    let before = fs::read(p.join(".git/index")).unwrap();
    let data = w.inventory();
    let g = &data["groups"][0];
    assert_eq!(g["commits"], 3);
    assert_eq!(g["base"], "refs/heads/main");
    assert_eq!(g["predictions"][0]["state"], "conflict", "{g}");
    let view = inspection::details(&p, &oid, Some(&other)).unwrap();
    assert_eq!(view["merge"]["files"][0], "one");
    assert_eq!(view["left"]["author"], "Test");
    assert!(view["patch"].as_str().unwrap().contains("other version"));
    assert_eq!(history(&p, 0, Some(&oid), "main version").unwrap().len(), 1);
    assert!(history(&p, 0, Some("--all"), "").is_err());
    assert_eq!(before, fs::read(p.join(".git/index")).unwrap());
    assert_eq!(oid, git(&p, &["rev-parse", "HEAD"]).unwrap());
    assert!(git(&p, &["merge", "parallel"]).is_err());
    assert_eq!(changes(&p, false).unwrap()[0]["code"], "UU");
    assert_eq!(inspection::working(&p).unwrap()["theirs"]["oid"], other);
}

#[test]
fn category_totals_and_ignored_folder_preview() {
    let (_tmp, mut w, p) = fixture();
    fs::write(p.join(".git/info/exclude"), "dist/\n").unwrap();
    let dir = p.join("dist");
    fs::create_dir(&dir).unwrap();
    let path = dir.join("bundle");
    fs::write(&path, [1; 256]).unwrap();
    fs::File::options()
        .write(true)
        .open(&path)
        .unwrap()
        .set_modified(UNIX_EPOCH + std::time::Duration::from_secs(1600000000))
        .unwrap();
    for i in 0..110 {
        fs::write(p.join(format!("file-{i}")), [1; 4]).unwrap()
    }
    let mut scan = storage::Scan::default();
    let tree = scan.measure(&p, &|_| {}).unwrap();
    let parts = tree["categories"].as_array().unwrap();
    assert_eq!(
        parts
            .iter()
            .map(|v| v["size"].as_u64().unwrap())
            .sum::<u64>(),
        700
    );
    assert_eq!(
        parts
            .iter()
            .find(|v| v["name"] == "Source & assets")
            .unwrap()["size"],
        4
    );
    let id = w.key(&p);
    w.paths.insert(id.clone(), p.clone());
    let (target, folder) = scan.targets.into_iter().next().unwrap();
    w.targets.insert(target.clone(), (id, folder));
    let review = w.trash_preview(target.clone()).unwrap();
    assert_eq!(review["item"]["bytes"], 256);
    assert!(w.trash_confirm("wrong".into()).is_err());
    assert!(w
        .trash_confirm(review["token"].as_str().unwrap().to_owned())
        .is_err());
    git(&p, &["add", "-f", "dist/bundle"]).unwrap();
    assert!(w.trash_preview(target).is_err());
    assert!(path.exists());
}

#[test]
fn submodule_pointer_requires_an_exact_local_round_trip() {
    let (_tmp, mut w, p) = fixture();
    let sub = p.join("plugin");
    let dir = p.join(".git/modules/plugin");
    fs::create_dir_all(&sub).unwrap();
    fs::create_dir_all(&dir).unwrap();
    git(&dir, &["init", "--bare"]).unwrap();
    git(&dir, &["config", "core.bare", "false"]).unwrap();
    git(&dir, &["config", "core.worktree", "../../../plugin"]).unwrap();
    fs::write(sub.join(".git"), "gitdir: ../.git/modules/plugin\n").unwrap();
    assert_eq!(metadata(&sub, &w.prefs.roots).unwrap(), dir);
    assert_eq!(w.inventory()["groups"].as_array().unwrap().len(), 2);
    fs::write(dir.join("config"), "[core]\nworktree = ../../../wrong\n").unwrap();
    assert!(metadata(&sub, &w.prefs.roots).is_err());
}
