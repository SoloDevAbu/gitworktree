import { useState, useEffect, useRef, useCallback } from "react";
import {
  Locations,
  ScanStatus,
  useCatalog,
} from "@/features/discovery/Discovery";
import { Explorer, Topology } from "@/features/repositories/Explorer";
import { Changes, Conflicts, History } from "@/features/git/Inspection";
import { Storage } from "@/features/storage/Storage";
import {
  call,
  candidate,
  bytes,
  date,
  status,
  relation,
  overlaps,
  type Group,
  type Row,
  type Preview,
} from "@/features/workspaces";

import { useAppearance, Theme } from "@/features/appearance/model";
import { Appearance } from "@/features/appearance/Appearance";
import { Icon } from "@/components/ui/Icon";
import {
  Navigation,
  CommandSearch,
  descriptions,
  shortcut,
  type View,
} from "@/features/navigation/Navigation";
import { Overview, Timeline, agents } from "@/features/dashboard/Overview";
import { latest, summarize } from "@/features/dashboard/metrics";
import { MergeStudio } from "@/features/git/MergeStudio";
import { Playground } from "@/features/Playground";
import { TimeMachine, WorkspacePicker } from "@/features/TimeMachine";
import { AccessGate, LicensePanel, Reminder } from "@/features/Access";
export function App() {
  return (
    <AccessGate>
      <Workspace />
    </AccessGate>
  );
}
export function Workspace() {
  const { saved, saving, apply, issue } = useAppearance();
  useEffect(() => {
    if (saved) localStorage.setItem("worktree-style", saved.theme);
  }, [saved]);
  const [graph, setGraph] = useState(false);
  const [agent, setAgent] = useState("All");
  const [branchQuery, filterBranch] = useState("");
  const section = useRef<HTMLElement>(null);
  const beforeSettings = useRef<View>("Projects");
  const [view, go] = useState<View>("Overview"),
    [repo, choose] = useState(""),
    [active, select] = useState(""),
    [query, search] = useState(""),
    [filter, limit] = useState("All"),
    [sort, order] = useState("Branch");
  const [busy, work] = useState(""),
    [error, fail] = useState(""),
    [palette, toggle] = useState(false),
    [mode, form] = useState(""),
    [text, read] = useState(""),
    [checked, check] = useState<string[]>([]),
    [review, preview] = useState<Preview>(),
    [stash, list] = useState<string[]>([]);
  const input = useRef<HTMLInputElement>(null),
    dialog = useRef<HTMLDialogElement>(null);
  const run = useCallback(async (label: string, job: () => Promise<void>) => {
    work(label);
    fail("");
    try {
      await job();
    } catch (e) {
      fail((e as Error)?.message ?? String(e));
    } finally {
      work("");
    }
  }, []);
  const { data, scan, measure, progress, start, cancel, paused } =
    useCatalog(fail);
  const [mountedAt] = useState(() => Date.now() / 1000);
  const observedAt = data?.updated || mountedAt;
  const refresh = useCallback(() => start(), [start]);
  const groups = data?.groups ?? [],
    visible = groups.filter((g) => !repo || g.key === repo);
  const group =
    visible.find((g) => g.rows.some((r) => r.id && r.id === active)) ??
    visible[0];
  const row =
    group?.rows.find((r) => r.id && r.id === active) ??
    group?.rows.find((r) => r.id);
  const id = row?.id ?? "",
    days = data?.days || 30;
  function change(req: Parameters<typeof call>[0]) {
    void run("Updating", async () => {
      await call(req);
      check([]);
      if (req.op === "forget" || req.op === "accept") {
        choose("");
        select("");
        close();
        go("Overview");
        await start(true, undefined, false, true);
      } else if (req.op !== "act" || req.kind !== "open") {
        await start(false, id);
      }
    });
  }
  function act(kind: string, value = "", extra = "") {
    change({ op: "act", id, kind, value, extra });
  }
  function show(oid: string) {
    void run("Reading", async () =>
      read(await call<string>({ op: "show", id, oid })),
    );
  }
  useEffect(() => {
    if (!id) return;
    let valid = true;
    const timeout = window.setTimeout(() => {
      if (view === "Stashes")
        void run("Stashes", async () => {
          const a = await call<string>({ op: "stashes", id });
          if (valid) list(a ? a.split("\n") : []);
        });
    }, 0);
    return () => {
      window.clearTimeout(timeout);
      valid = false;
    };
  }, [view, id, run, data]);
  useEffect(() => {
    function key(e: KeyboardEvent) {
      if (dialog.current?.open) return;
      if (e.key === "Escape") {
        select("");
        return;
      }
      if (!(e.metaKey || e.ctrlKey)) return;
      const k = e.key.toLowerCase();
      if (!["k", "f", "o", "n", "r", ","].includes(k)) return;
      e.preventDefault();
      if (k === "k") toggle(true);
      if (k === "f") {
        go("Worktrees");
        window.setTimeout(() => input.current?.focus());
      }
      if (k === "o") go("Settings");
      if (k === "n" && id) form("New worktree");
      if (k === "," && view !== "Settings") {
        beforeSettings.current = view;
        go("Settings");
      }
      if (k === "r" && !busy) void run("Refreshing", refresh);
    }
    window.addEventListener("keydown", key);
    return () => window.removeEventListener("keydown", key);
  }, [refresh, id, run, busy, view]);
  const modal = !!(palette || text || mode || review);
  useEffect(() => {
    if (modal) {
      dialog.current?.showModal();
      dialog.current?.querySelector<HTMLInputElement>("input")?.focus();
    } else dialog.current?.close();
  }, [modal]);
  function close() {
    toggle(false);
    read("");
    form("");
    preview(undefined);
  }
  const last = (r: Row) => {
    const g = groups.find((g) => g.rows.includes(r));
    return g ? latest(g, r) : r.last;
  };
  const matches = (r: Row) =>
    (agent === "All" || (r.agent ?? "Unknown") === agent) &&
    [r.name, r.branch, r.path, r.state, r.agent]
      .join(" ")
      .toLowerCase()
      .includes(query.toLowerCase()) &&
    (filter === "All" ||
      (filter === "Modified" && !!r.files?.length) ||
      (filter === "Prunable" && !!r.prune) ||
      (filter === "Review candidates" && recommended(r)) ||
      status(r) === filter ||
      (filter === "Inactive" &&
        last(r) > 0 &&
        observedAt - last(r) > days * 86400));
  const table = ["Worktrees", "Cleanup"].includes(view);
  const recommended = (r: Row) => {
    const g = groups.find((group) => group.rows.includes(r));
    return !!g && candidate(g, r, last(r), observedAt - days * 86400);
  };
  function navigate(v: View) {
    if (
      v === "Overview" ||
      v === "Projects" ||
      v === "Conflicts" ||
      v === "Activity" ||
      (v === "Storage" && view !== "Cleanup")
    ) {
      choose("");
      select("");
    }
    if (v === "Settings" && view !== "Settings") beforeSettings.current = view;
    go(v);
    close();
    if (view === "Settings" && beforeSettings.current === v) return;
    filterBranch("");
    if (v !== "Settings") {
      search("");
      limit("All");
      check([]);
      setAgent("All");
    }

    if (section.current) section.current.scrollTop = 0;
  }
  function open(v: View, key = "", statusFilter = "All", agentFilter = "All") {
    navigate(v === "Repositories" ? "Projects" : v);
    setGraph(false);
    limit(statusFilter);
    setAgent(agentFilter);
    choose(key);
    select("");
  }
  function focus(g: Group, r?: Row, v?: View) {
    if (v) {
      open(v, g.key);
      select(r?.id ?? "");
      return;
    }
    if (r) {
      select(active === r.id ? "" : r.id);
      return;
    }
    open("Worktrees", g.key);
  }
  const dashboard = view === "Overview";
  const add = (
    <button
      className="primary"
      onClick={() =>
        dashboard ? form("Add Repository") : navigate("Settings")
      }
    >
      <Icon name="plus" size={16} />{" "}
      {dashboard ? "Add Repository" : "Locations"}
    </button>
  );
  const tabs: View[] =
    repo && group && view !== "Settings" && view !== "Conflicts"
      ? [
          "Worktrees",
          "Changes",
          "Branches",
          "Git graph",
          "Storage",
          "Stashes",
          ...(view === "Cleanup" || view === "Storage"
            ? ["Cleanup" as const]
            : []),
        ]
      : view === "Storage" || view === "Cleanup"
        ? ["Storage", "Cleanup"]
        : [];
  const locations = (
    <Locations
      first={!data?.roots.length}
      onSave={(ticket, replace) => change({ op: "accept", ticket, replace })}
    />
  );
  if (!saved)
    return (
      <div className="boot" role="status" aria-label="Loading appearance" />
    );
  const art = saved.backgrounds[saved.theme];
  return (
    <Theme.Provider value={saved.theme}>
      <div
        className="shell"
        data-view={view}
        data-font={saved.fontSize}
        data-theme={saved.theme}
        data-main={art.main}
        data-sidebar={art.sidebar}
      >
        <Navigation view={view} navigate={navigate} data={data} />
        <main>
          <header>
            <div className="intro">
              <h1>
                {repo && group && tabs.length
                  ? group.name
                  : view === "Git graph"
                    ? "History"
                    : view}
              </h1>
              <p>
                {repo && group && tabs.length
                  ? (row?.branch || row?.name || "") +
                    " · " +
                    (group.base || "No base")
                  : descriptions[view]}
              </p>
            </div>
            <div className="header-actions">
              <button
                className="search"
                onClick={() => toggle(true)}
                aria-label="Search and commands"
              >
                <Icon name="search" size={19} />
                <span>Search repositories, branches, or worktrees…</span>
                <kbd>{shortcut}K</kbd>
              </button>
              {view === "Worktrees" && id ? (
                <button
                  className="primary"
                  onClick={() => form("New worktree")}
                >
                  <Icon name="plus" /> New Worktree
                </button>
              ) : (
                add
              )}
            </div>
          </header>
          <Reminder />
          {error && (
            <div className="warning" role="alert">
              {error} <button onClick={() => fail("")}>Dismiss</button>
            </div>
          )}
          {data && !data.git && (
            <div className="warning">Install Git and restart Worktree.</div>
          )}
          {!!data?.errors && (
            <div className="warning">
              {data.errors} locations or Git queries could not be read.
            </div>
          )}
          {!!data?.issues.length && (
            <details className="warning">
              <summary>Review skipped projects</summary>
              {data.issues.map(([p, e]) => (
                <div className="warning" key={p}>
                  {p} · {e}
                </div>
              ))}
            </details>
          )}
          <div className="content">
            <section ref={section} key={view} aria-label={view}>
              {tabs.length > 0 && (
                <div className="tabs">
                  {tabs.map((t) => (
                    <button
                      key={t}
                      aria-current={view === t ? "page" : undefined}
                      onClick={() => {
                        navigate(t);
                        choose(repo);
                        select(active);
                      }}
                    >
                      {t === "Git graph" ? "History" : t}
                    </button>
                  ))}
                </div>
              )}
              {!data ? (
                <p role="status">
                  {error
                    ? "Unable to open the workspace. Retry with Refresh."
                    : "Opening local workspace…"}
                </p>
              ) : (dashboard || view === "Projects") && !data.roots.length ? (
                <div className="panel setup">{locations}</div>
              ) : dashboard && groups.length ? (
                <Overview
                  data={data}
                  scan={scan}
                  now={observedAt}
                  busy={progress ? "Scanning" : busy}
                  recommended={recommended}
                  open={open}
                  scanStorage={() => void start(false, undefined, true)}
                />
              ) : view === "Projects" && groups.length ? (
                <Explorer
                  groups={groups}
                  scan={scan}
                  now={observedAt}
                  active={active}
                  select={focus}
                />
              ) : view === "Merge Studio" ? (
                <div className="panel">
                  {group && row && id ? (
                    <>
                      <WorkspacePicker
                        groups={groups}
                        id={id}
                        choose={(value) => {
                          choose("");
                          select(value);
                        }}
                      />
                      <MergeStudio
                        key={id}
                        group={group}
                        selected={row}
                        editors={data.editors}
                        refresh={() => start(true)}
                        preview={(r) => focus(group, r, "Playground")}
                        recover={() => focus(group, row, "Time Machine")}
                        conflicts={() => navigate("Conflicts")}
                      />
                    </>
                  ) : (
                    <p>Choose an approved project first.</p>
                  )}
                </div>
              ) : view === "Playground" ? (
                <div className="panel">
                  {group && row && id ? (
                    <>
                      <WorkspacePicker
                        groups={groups}
                        id={id}
                        choose={(value) => {
                          choose("");
                          select(value);
                        }}
                      />
                      <Playground
                        key={id}
                        group={group}
                        original={row}
                        editors={data.editors}
                        keep={(r) => focus(group, r, "Merge Studio")}
                        create={() => form("New worktree")}
                        cleanup={() => open("Cleanup", group.key)}
                      />
                    </>
                  ) : (
                    <p>Choose an approved project first.</p>
                  )}
                </div>
              ) : view === "Time Machine" ? (
                <div className="panel">
                  {id && (
                    <WorkspacePicker
                      groups={groups}
                      id={id}
                      choose={(value) => {
                        choose("");
                        select(value);
                      }}
                    />
                  )}
                  <TimeMachine key={id} id={id} />
                </div>
              ) : view === "Conflicts" ? (
                <Conflicts
                  groups={visible}
                  onOpen={(g, r) => focus(g, r, "Changes")}
                />
              ) : view === "Settings" ? (
                <div className="panel settings">
                  {locations}
                  <LicensePanel />
                  <Appearance
                    value={saved}
                    saving={saving}
                    apply={apply}
                    issue={issue}
                  />
                  <h3>Inactivity threshold</h3>
                  <select
                    aria-label="Inactivity"
                    value={days}
                    onChange={(e) =>
                      change({
                        op: "settings",
                        days: Number(e.target.value),
                      })
                    }
                  >
                    {[7, 14, 30, 60, 90].map((t) => (
                      <option key={t} value={t}>
                        {t} days
                      </option>
                    ))}
                  </select>
                  <h3>Trusted locations</h3>
                  <p>
                    Only approve folders containing repositories you trust.
                    Removing a location stops discovery. Local saves stay in
                    Time Machine for export or reviewed removal.
                  </p>
                  {data.roots.map((p, index) => (
                    <div className="line" key={p}>
                      <b>{p}</b>
                      <button
                        onClick={() => {
                          choose("");
                          select("");
                          change({ op: "forget", index });
                        }}
                      >
                        Forget
                      </button>
                    </div>
                  ))}
                  <button onClick={() => void start(true)}>
                    Rescan all locations
                  </button>
                </div>
              ) : view === "Activity" ? (
                <div className="panel">
                  <div className="tools">
                    <h2>Local changes this session</h2>
                    <button
                      disabled={!data.activity.length}
                      onClick={() => change({ op: "clear" })}
                    >
                      Clear history
                    </button>
                  </div>
                  <Timeline data={data} now={observedAt} />
                </div>
              ) : !groups.length ? (
                <div className="welcome">
                  <Icon name="Branches" size={44} />
                  <h1>
                    {progress
                      ? "Looking for repositories…"
                      : data.roots.length
                        ? "No repositories found"
                        : "Bring your worktrees together"}
                  </h1>
                  <p>
                    Choose a trusted Git repository or a folder of trusted
                    projects.
                    <br />
                    Worktree discovers linked workspaces locally. Fetching is
                    manual.
                  </p>
                  {add}
                </div>
              ) : (
                <>
                  {table ? (
                    <div className="panel table-panel">
                      {view === "Worktrees" && group && (
                        <>
                          <div className="tools">
                            <button
                              aria-pressed={!graph}
                              onClick={() => setGraph(false)}
                            >
                              List
                            </button>
                            <button
                              aria-pressed={graph}
                              onClick={() => setGraph(true)}
                            >
                              Worktree graph
                            </button>
                            <button onClick={() => void start(false, id)}>
                              Refresh project
                            </button>
                          </div>
                          {graph && (
                            <Topology
                              group={group}
                              scan={scan}
                              select={focus}
                            />
                          )}
                        </>
                      )}
                      {!(view === "Worktrees" && graph) && (
                        <>
                          <div className="tools">
                            <select
                              aria-label="Repository"
                              value={repo}
                              onChange={(e) => {
                                choose(e.target.value);
                                select("");
                                check([]);
                              }}
                            >
                              <option value="">All repositories</option>
                              {groups.map((g) => (
                                <option key={g.key} value={g.key}>
                                  {g.name}
                                </option>
                              ))}
                            </select>
                            <input
                              aria-label="Search worktrees"
                              ref={input}
                              placeholder="Search branch or path"
                              value={query}
                              onChange={(e) => search(e.target.value)}
                            />
                            <select
                              aria-label="Filter"
                              value={filter}
                              onChange={(e) => limit(e.target.value)}
                            >
                              {[
                                "All",
                                "Review candidates",
                                ...(view === "Cleanup" ? ["Prunable"] : []),
                                "Clean",
                                "Modified",
                                "Locked",
                                "Detached",
                                "Inactive",
                                "Missing",
                                "Broken",
                                "Approval required",
                              ].map((s) => (
                                <option key={s}>{s}</option>
                              ))}
                            </select>
                            <select
                              aria-label="Agent"
                              value={agent}
                              onChange={(e) => setAgent(e.target.value)}
                            >
                              <option value="All">All agents</option>
                              {[...agents, "Unknown"].map((a) => (
                                <option key={a}>{a}</option>
                              ))}
                            </select>
                            <select
                              aria-label="Sort by"
                              value={sort}
                              onChange={(e) => order(e.target.value)}
                            >
                              {["Branch", "Activity", "Size", "Status"].map(
                                (s) => (
                                  <option key={s}>{s}</option>
                                ),
                              )}
                            </select>
                          </div>
                          {view === "Cleanup" && (
                            <>
                              <p>
                                Review inactive, merged worktrees. Ignored
                                files, active work, missing tracking information
                                and local changes block removal. Branches are
                                retained.
                              </p>
                              <button
                                onClick={() => {
                                  limit("Review candidates");
                                  order("Size");
                                }}
                              >
                                Show candidates by size
                              </button>
                              <button
                                disabled={!checked.length}
                                onClick={() =>
                                  void run("Checking", async () =>
                                    preview(
                                      await call<Preview>({
                                        op: "preview",
                                        ids: checked,
                                      }),
                                    ),
                                  )
                                }
                              >
                                Review {checked.length} selected
                              </button>
                            </>
                          )}
                          {visible.map((g) => {
                            const size = scan
                              ? summarize(g, scan).size
                              : undefined;
                            return (
                              <details open key={g.key}>
                                <summary>
                                  {g.name}
                                  <small>
                                    {g.rows.length} worktree
                                    {g.rows.length === 1 ? "" : "s"} ·{" "}
                                    {g.branches.length}{" "}
                                    {g.branches.length === 1
                                      ? "branch"
                                      : "branches"}
                                    {size !== undefined &&
                                      " · " +
                                        bytes(size) +
                                        " exclusive" +
                                        (scan?.errors ? " (partial)" : "")}
                                  </small>
                                </summary>
                                {g.rows
                                  .filter(matches)
                                  .sort((a, b) =>
                                    sort === "Activity"
                                      ? last(b) - last(a)
                                      : sort === "Size"
                                        ? (scan?.trees[b.id]?.size ?? 0) -
                                          (scan?.trees[a.id]?.size ?? 0)
                                        : sort === "Status"
                                          ? status(a).localeCompare(status(b))
                                          : a.branch.localeCompare(b.branch),
                                  )
                                  .map((r) => (
                                    <div
                                      key={r.path}
                                      className="workspace"
                                      data-selected={
                                        r.id !== "" && r.id === active
                                      }
                                    >
                                      {view === "Cleanup" && r.prune && (
                                        <button
                                          onClick={() =>
                                            change({
                                              op: "prune",
                                              key: r.prune!,
                                            })
                                          }
                                        >
                                          Review pruning
                                        </button>
                                      )}
                                      {view === "Cleanup" && !r.prune && (
                                        <input
                                          type="checkbox"
                                          aria-label={r.path}
                                          disabled={
                                            !r.id ||
                                            r.main ||
                                            r.locked ||
                                            !!r.files?.length
                                          }
                                          checked={checked.includes(r.id)}
                                          onChange={(e) =>
                                            check(
                                              e.target.checked
                                                ? [...checked, r.id]
                                                : checked.filter(
                                                    (s) => s !== r.id,
                                                  ),
                                            )
                                          }
                                        />
                                      )}
                                      <button
                                        disabled={!r.id}
                                        className="row"
                                        onClick={() =>
                                          select(active === r.id ? "" : r.id)
                                        }
                                      >
                                        <div>
                                          <b>
                                            <Icon name="Branches" size={16} />
                                            {r.branch ||
                                              r.head.slice(0, 8) ||
                                              r.name}
                                          </b>
                                          {r.main && <small> Main</small>}
                                          {view === "Cleanup" &&
                                            recommended(r) && (
                                              <small> · Review candidate</small>
                                            )}
                                          {r.agent && (
                                            <small> · {r.agent}</small>
                                          )}
                                          <small
                                            className="path"
                                            title={r.path}
                                          >
                                            {r.path}
                                          </small>
                                        </div>
                                        <span
                                          className={
                                            "badge " +
                                            (r.files?.length
                                              ? "dirty"
                                              : status(r) === "Clean"
                                                ? "clean"
                                                : "")
                                          }
                                        >
                                          {status(r)} {r.files?.length || ""}
                                        </span>
                                        <small>{date(last(r))}</small>
                                        <small>
                                          {scan?.trees[r.id]
                                            ? bytes(scan.trees[r.id]!.size)
                                            : "—"}
                                        </small>
                                      </button>
                                    </div>
                                  ))}
                                {!g.rows.some(matches) && (
                                  <p>No matching worktrees.</p>
                                )}
                              </details>
                            );
                          })}
                        </>
                      )}
                    </div>
                  ) : view === "Storage" ? (
                    <Storage
                      groups={groups}
                      key={repo}
                      initialTree={active}
                      scope={repo}
                      scan={scan}
                      busy={!!progress}
                      rescan={() => void start(false, undefined, true)}
                      refresh={refresh}
                    />
                  ) : !id ? (
                    <div className="panel">
                      <p>Choose an accessible worktree.</p>
                      <button onClick={() => open("Worktrees")}>
                        All worktrees
                      </button>
                    </div>
                  ) : (
                    <div className="panel repo-detail">
                      <div className="tools">
                        <select
                          aria-label="Workspace"
                          value={id}
                          onChange={(e) => {
                            choose(
                              groups.find((g) =>
                                g.rows.some((r) => r.id === e.target.value),
                              )?.key ?? "",
                            );
                            select(e.target.value);
                            filterBranch("");
                          }}
                        >
                          {groups.flatMap((g) =>
                            g.rows
                              .filter((r) => r.id)
                              .map((r) => (
                                <option value={r.id} key={r.id}>
                                  {g.name} / {r.branch || r.name}
                                </option>
                              )),
                          )}
                        </select>
                        <button onClick={() => act("fetch")}>
                          Fetch origin
                        </button>
                      </div>
                      <p>
                        Local refs · Last successful fetch{" "}
                        {date(group?.fetched)} · Base{" "}
                        {group?.base || "not selected"}{" "}
                        {group?.base && !group.explicitBase ? "(inferred)" : ""}
                      </p>
                      {view === "Changes" && row && (
                        <Changes
                          row={row}
                          editors={data.editors}
                          launch={(v) => act("open", v)}
                        />
                      )}
                      {view === "Branches" && group && (
                        <p>
                          {group.branches.length} local ·{" "}
                          {group.remotes?.length ?? 0} remote-tracking ·{" "}
                          {group.commits ?? "—"} unique commits
                        </p>
                      )}
                      {view === "Branches" && (
                        <>
                          <div className="tools">
                            <input
                              type="search"
                              aria-label="Filter branches"
                              placeholder="Filter branches"
                              value={branchQuery}
                              onChange={(e) => filterBranch(e.target.value)}
                            />
                            <button
                              className="primary"
                              onClick={() => form("New branch")}
                            >
                              <Icon name="plus" /> New branch
                            </button>
                          </div>
                          {group?.branches
                            .filter((b) =>
                              b.name
                                .toLowerCase()
                                .includes(branchQuery.toLowerCase()),
                            )
                            .map((b) => (
                              <div className="branch" key={b.name}>
                                <b>
                                  {b.name}{" "}
                                  {group?.rows.find((r) => r.branch === b.name)
                                    ?.name &&
                                    " · " +
                                      group.rows.find(
                                        (r) => r.branch === b.name,
                                      )?.name}{" "}
                                  <span>
                                    {relation(b)}{" "}
                                    {Number(b.time) > 0 &&
                                    observedAt - Number(b.time) > days * 86400
                                      ? " · Inactive"
                                      : ""}
                                  </span>
                                </b>
                                <p>
                                  {date(b.time)} · {b.count ?? "—"}{" "}
                                  {b.count === 1 ? "commit" : "commits"} · Base{" "}
                                  {b.base
                                    ? "↑ " + b.base[0] + " ↓ " + b.base[1]
                                    : "unknown"}{" "}
                                  · {b.up || "No upstream"}{" "}
                                  {b.tracking
                                    ? "↑ " +
                                      b.tracking[0] +
                                      " ↓ " +
                                      b.tracking[1]
                                    : ""}{" "}
                                  {b.tracking?.[0] ? "Unpushed" : ""}
                                </p>
                                <div className="tools">
                                  {["base", "switch", "delete"].map((k) => (
                                    <button
                                      key={k}
                                      onClick={() => act(k, b.name)}
                                    >
                                      {k === "base" ? "Set base" : k}
                                    </button>
                                  ))}
                                  <button
                                    onClick={() => form("Rename " + b.name)}
                                  >
                                    Rename
                                  </button>
                                </div>
                              </div>
                            ))}
                        </>
                      )}
                      {view === "Branches" &&
                        group?.remotes?.map((b) => (
                          <div className="line" key={b.name}>
                            <code>{b.name}</code>
                            <small>{b.oid.slice(0, 9)}</small>
                          </div>
                        ))}
                      {view === "Git graph" && group && (
                        <History key={id + row?.head} id={id} group={group} />
                      )}
                      {view === "Stashes" &&
                        (!stash.length ? (
                          <p>No stashes.</p>
                        ) : (
                          stash.map((s, i) => {
                            const [oid = "", title] = s.split("\t");
                            return (
                              <div className="line" key={i}>
                                <button onClick={() => show(oid)}>
                                  {title}
                                </button>
                                <button
                                  onClick={() => act("apply", oid, String(i))}
                                >
                                  Apply
                                </button>
                                <button
                                  onClick={() => act("drop", oid, String(i))}
                                >
                                  Delete
                                </button>
                              </div>
                            );
                          })
                        ))}
                    </div>
                  )}
                </>
              )}
            </section>
            {active &&
              row?.id === active &&
              group &&
              (table || view === "Projects") && (
                <article>
                  <button
                    className="close"
                    aria-label="Close details"
                    onClick={() => select("")}
                  >
                    <Icon name="close" size={17} />
                  </button>
                  <h2>{row.branch || "Detached HEAD"}</h2>
                  <p>{row.path}</p>
                  <code>{row.head.slice(0, 12)}</code>
                  <p>
                    Agent ·{" "}
                    {row.agent
                      ? row.agent + " (worktree.agent config)"
                      : "Unknown"}
                  </p>
                  <div className="tools">
                    {["Explorer", "Terminal", ...(data?.editors ?? [])].map(
                      (v) => (
                        <button key={v} onClick={() => act("open", v)}>
                          {v === "Explorer" ? "Show folder" : v}
                        </button>
                      ),
                    )}
                  </div>
                  <div className="tools">
                    {(["Changes", "Git graph", "Storage"] as View[]).map(
                      (v) => (
                        <button key={v} onClick={() => focus(group, row, v)}>
                          {v === "Git graph" ? "History" : v}
                        </button>
                      ),
                    )}
                  </div>
                  <h3>Changes</h3>
                  {!row.files?.length && (
                    <p>
                      {row.files ? "Clean working tree" : "Status unavailable"}
                    </p>
                  )}
                  {row.files?.map((f) => (
                    <p key={f.file}>
                      <code>
                        {f.code === "??"
                          ? "Untracked"
                          : [
                              f.code[0] !== " " ? "Staged" : "",
                              f.code[1] !== " " ? "Unstaged" : "",
                            ].join(" ")}{" "}
                        {f.code}
                      </code>{" "}
                      {f.file}
                    </p>
                  ))}
                  <h3>Parallel changes</h3>
                  {overlaps(group, row).map(({ q, files }) => (
                    <div key={q.path}>
                      <b>{q.branch || q.name}</b>
                      <p>
                        {files.join(", ") || "No overlap detected"}
                        {!row.committed || !q.committed
                          ? " · Committed comparison incomplete"
                          : " · Includes commits since base"}
                      </p>
                      <button
                        onClick={() =>
                          void run("Comparing", async () =>
                            read(
                              await call<string>({
                                op: "compare",
                                id,
                                other: q.id,
                              }),
                            ),
                          )
                        }
                      >
                        Check committed changes
                      </button>
                    </div>
                  ))}
                </article>
              )}
          </div>
          <footer>
            <button
              disabled={!!busy}
              onClick={() => void run("Refreshing", refresh)}
            >
              <Icon name="refresh" size={14} />
              Refresh
            </button>
            <span role="status">{busy || ""}</span>
            {progress ? (
              <ScanStatus
                key={progress.job}
                progress={progress}
                cancel={cancel}
              />
            ) : (
              <>
                {paused && <span>Scan cancelled · Partial results</span>}{" "}
                {!!data?.roots.length && (
                  <button onClick={() => void start(true)}>Rescan All</button>
                )}
              </>
            )}
            <div className="push" />
            {!progress &&
              (data?.watching ? "Watching projects" : "Manual refresh")}
          </footer>
        </main>
        <dialog ref={dialog} onCancel={close}>
          <button className="close" aria-label="Close dialog" onClick={close}>
            <Icon name="close" size={17} />
          </button>
          {palette && (
            <CommandSearch
              data={data}
              jump={(v, key, id, branch) => {
                if (key) {
                  open(v, key);
                  select(id || "");
                  filterBranch(branch || "");
                } else navigate(v);
              }}
            />
          )}
          {text && <pre>{text}</pre>}
          {mode === "Add Repository" ? (
            <Locations
              initialScope="folders"
              first={!data?.roots.length}
              onSave={(ticket, replace) =>
                change({ op: "accept", ticket, replace })
              }
            />
          ) : (
            mode && (
              <form
                onSubmit={(e) => {
                  e.preventDefault();
                  const f = new FormData(e.currentTarget);
                  const v = String(f.get("name"));
                  if (mode === "New worktree")
                    act(
                      f.get("existing") ? "tree" : "newTree",
                      v,
                      String(f.get("base")),
                    );
                  else if (mode === "New branch") act("create", v);
                  else act("rename", mode.slice(7), v);
                  close();
                }}
              >
                <h2>{mode}</h2>
                <p>{row?.path}</p>
                <input name="name" placeholder="Branch name" required />
                {mode === "New worktree" && (
                  <>
                    <label>
                      <input type="checkbox" name="existing" /> Use existing
                      branch
                    </label>
                    <label>
                      New branch starts from
                      <select name="base" defaultValue={row?.head}>
                        <option value={row?.head}>
                          Selected HEAD · {row?.head.slice(0, 9)}
                        </option>
                        {group?.branches.map((b) => (
                          <option key={b.name} value={b.oid}>
                            {b.name}
                          </option>
                        ))}
                      </select>
                    </label>
                  </>
                )}
                <button className="primary">Continue</button>
              </form>
            )
          )}
          {review && (
            <>
              <h2>Review removal</h2>
              {review.blocked.map(([p, e]) => (
                <p key={p}>
                  {p} · Protected · {e}
                </p>
              ))}
              {review.items.map((t) => (
                <p key={t.path}>
                  {t.path} · {t.metadata} · {bytes(t.bytes)} estimated · Keep{" "}
                  {t.branch}
                </p>
              ))}
              {!!review.items.length && (
                <button
                  onClick={() => {
                    close();
                    void run("Removing", async () => {
                      const result = await call<string[]>({
                        op: "confirm",
                        token: review.token,
                      });
                      check([]);
                      measure(undefined);
                      select("");
                      read(result.join("\n"));
                      await refresh();
                    });
                  }}
                >
                  Confirm individually
                </button>
              )}
            </>
          )}
        </dialog>
      </div>
    </Theme.Provider>
  );
}
