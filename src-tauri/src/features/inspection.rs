use super::*;
pub fn commit(p: &Path, oid: &str) -> R<()> {
    if !valid_oid(oid) || git(p, &["cat-file", "-t", oid])? != "commit" {
        return Err("Unknown commit");
    }
    Ok(())
}
pub fn info(p: &Path, oid: &str) -> R<Value> {
    commit(p, oid)?;
    let raw = git(
        p,
        &[
            "show",
            "--no-patch",
            "--format=%an%x00%at%x00%cn%x00%ct%x00%P%x00%B",
            oid,
            "--",
        ],
    )?;
    let mut parts = raw.splitn(6, '\0');
    Ok(
        json!({"oid":oid,"author":parts.next(),"time":parts.next(),"committer":parts.next(),"committed":parts.next(),"parents":parts.next(),"message":parts.next()}),
    )
}
pub fn prediction(p: &Path, left: &str, right: &str) -> Value {
    let mut files = vec![];
    let state = if !valid_oid(left) || !valid_oid(right) {
        "unknown"
    } else {
        match git_status(
            p,
            &[
                "merge-tree",
                "--write-tree",
                "--name-only",
                "--no-messages",
                "-z",
                left,
                right,
            ],
        ) {
            Ok((_, true)) => "clean",
            Ok((raw, false)) => {
                files = raw
                    .split_terminator('\0')
                    .skip(1)
                    .take_while(|v| !v.is_empty())
                    .map(String::from)
                    .collect();
                "conflict"
            }
            Err(_) => "unknown",
        }
    };
    json!({"left":left,"right":right,"files":files,"state":state})
}
pub fn details(p: &Path, oid: &str, other: Option<&str>) -> R<Value> {
    let left = info(p, oid)?;
    let (mut args, right, merge) = if let Some(b) = other {
        let right = info(p, b)?;
        (
            vec![
                "diff",
                "--no-ext-diff",
                "--no-textconv",
                "--stat",
                "-p",
                oid,
                b,
                "--",
            ],
            Some(right),
            Some(prediction(p, oid, b)),
        )
    } else {
        (
            vec![
                "show",
                "--format=",
                "--no-ext-diff",
                "--no-textconv",
                "--first-parent",
                "--stat",
                "-p",
                oid,
                "--",
            ],
            None,
            None,
        )
    };
    let patch = git(p, &args)?;
    args.retain(|a| *a != "--stat" && *a != "-p");
    args.insert(1, "--numstat");
    let stats = git(p, &args)?;
    Ok(
        json!({"left":left,"right":right,"merge":merge,"stats":stats,"patch":patch.chars().take(200000).collect::<String>(),"truncated":patch.chars().count()>200000}),
    )
}
pub fn working(p: &Path) -> R<Value> {
    let mut diffs = vec![];
    for kind in ["--cached", "--cc"] {
        let patch = git(
            p,
            &[
                "diff",
                "--no-ext-diff",
                "--no-textconv",
                "--ignore-submodules=dirty",
                kind,
                "--",
            ],
        )?;
        diffs.push(patch.chars().take(150000).collect::<String>())
    }
    let side = |name: &str| {
        git(p, &["rev-parse", "--verify", name])
            .ok()
            .and_then(|v| info(p, &v).ok())
    };
    Ok(
        json!({"diffs":diffs,"ours":side("HEAD"),"theirs":side("MERGE_HEAD").or_else(||side("CHERRY_PICK_HEAD")).or_else(||side("REBASE_HEAD"))}),
    )
}
fn paths(row: &Value) -> BTreeSet<&str> {
    let mut paths = BTreeSet::new();
    for entry in row["files"].as_array().into_iter().flatten() {
        for key in ["file", "old"] {
            if let Some(path) = entry[key].as_str() {
                paths.insert(path);
            }
        }
    }
    for entry in row["committed"].as_array().into_iter().flatten() {
        if let Some(path) = entry.as_str() {
            paths.insert(path);
        }
    }
    paths
}
impl Workspace {
    pub(super) fn predict(&mut self, p: &Path, rows: &[Value], base: Option<&str>) -> Vec<Value> {
        let mut result = vec![];
        let mut pairs = BTreeSet::new();
        let sets: Vec<_> = rows.iter().map(paths).collect();
        for (i, r) in rows.iter().enumerate() {
            if r["state"] != "Ready" {
                continue;
            }
            let Some(a) = r["head"].as_str().filter(|v| valid_oid(v)) else {
                continue;
            };
            let others = rows
                .iter()
                .enumerate()
                .skip(i + 1)
                .filter(|(j, q)| q["state"] == "Ready" && !sets[i].is_disjoint(&sets[*j]))
                .filter_map(|(_, q)| Some((q["head"].as_str()?, q["name"].as_str()?)));
            for (b, name) in base.map(|v| (v, "Base")).into_iter().chain(others) {
                if a == b || !pairs.insert((a, b)) {
                    continue;
                }
                if self
                    .job
                    .as_ref()
                    .is_some_and(|(_, flag)| flag.load(Ordering::Relaxed))
                {
                    return result;
                }
                let key = format!("{}:{a}:{b}", self.key(p));
                let mut item = self
                    .predictions
                    .entry(key)
                    .or_insert_with(|| prediction(p, a, b))
                    .clone();
                item["a"] = r["name"].clone();
                item["b"] = json!(name);
                result.push(item);
            }
        }
        result
    }
}
