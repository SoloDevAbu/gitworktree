import { useEffect, useRef, useState } from "react";
import { call } from "../workspaces";
import type { Version } from "../TimeMachine";
import {
  ChevronRight,
  ChevronDown,
  FolderGit2,
  GitBranch,
  GitFork,
  GitMerge,
} from "lucide-react";
import {
  bytes,
  date,
  overlaps,
  status,
  type Group,
  type Row,
  type Scan,
} from "@/features/workspaces";
import { ago, latest, summarize } from "@/features/dashboard/metrics";
import type { View } from "@/features/navigation/Navigation";
function label(n: number | undefined, singular: string) {
  return (
    (n ?? "—") +
    " " +
    singular +
    (n === 1 ? "" : singular.endsWith("branch") ? "es" : "s")
  );
}
type Select = (g: Group, r?: Row, v?: View) => void;
export function Explorer({
  groups,
  scan,
  now,
  select,
  active,
}: {
  groups: Group[];
  scan: Scan | undefined;
  now: number;
  select: Select;
  active: string;
}) {
  const [expanded, toggle] = useState<string[]>(() =>
      groups.length === 1 && groups[0]!.rows.length > 1 ? [groups[0]!.key] : [],
    ),
    [query, search] = useState(""),
    [sort, order] = useState("Recent"),
    [filter, limit] = useState("All projects");
  const term = query.trim().toLowerCase(),
    rows = groups.flatMap((g) => g.rows);
  const list = groups
    .map((g) => summarize(g, scan))
    .filter(
      ({ group: g, changes }) =>
        [
          g.name,
          ...g.rows.flatMap((r) => [r.name, r.branch, r.path, r.agent]),
          ...g.branches.map((b) => b.name),
        ]
          .join(" ")
          .toLowerCase()
          .includes(term) &&
        (filter === "All projects" ||
          (filter === "Changed" && changes) ||
          (filter === "Parallel" && g.rows.length > 1) ||
          (filter === "Conflicts" && conflicts(g))),
    )
    .sort((a, b) =>
      sort === "Storage"
        ? (b.size ?? -1) - (a.size ?? -1)
        : sort === "Name"
          ? a.group.name.localeCompare(b.group.name)
          : b.time - a.time,
    );
  const total =
    scan && Object.values(scan.trees).reduce((n, t) => n + t.size, scan.shared);
  return (
    <div className="explorer">
      <div className="totals">
        {[
          [groups.length, "project"],
          [rows.filter((r) => r.state !== "Bare").length, "worktree"],
          [groups.reduce((n, g) => n + g.branches.length, 0), "local branch"],
          [
            rows.some((r) => r.state === "Refreshing")
              ? "—"
              : rows.filter((r) => r.files?.length).length,
            "changed worktree",
          ],
          [
            total == null ? "—" : bytes(total) + (scan?.errors ? "*" : ""),
            "on disk",
          ],
        ].map(([n, label]) => (
          <span key={label}>
            <strong>{n}</strong>
            {n === 1 || label === "on disk"
              ? label
              : label === "local branch"
                ? "local branches"
                : label + "s"}
          </span>
        ))}
      </div>
      <div className="tools">
        <input
          type="search"
          aria-label="Filter projects"
          placeholder="Filter by project, path, branch or agent"
          value={query}
          onChange={(e) => search(e.target.value)}
        />
        <select
          aria-label="Project filter"
          value={filter}
          onChange={(e) => limit(e.target.value)}
        >
          {["All projects", "Changed", "Parallel", "Conflicts"].map((x) => (
            <option key={x}>{x}</option>
          ))}
        </select>
        <select
          aria-label="Project order"
          value={sort}
          onChange={(e) => order(e.target.value)}
        >
          {["Recent", "Name", "Storage"].map((x) => (
            <option key={x}>{x}</option>
          ))}
        </select>
      </div>
      <div className="catalog">
        <div className="project-line columns">
          <span>Project / worktree</span>
          <span>Branches</span>
          <span>Changes</span>
          <span>Activity</span>
          <span>Storage</span>
        </div>
        {list.map(({ group: g, time, changes, unknown, size }) => {
          const open = expanded.includes(g.key) || !!term,
            path = g.rows.find((r) => r.main)?.path || g.key,
            count = conflicts(g);
          return (
            <div key={g.key} className="project-block">
              <div className="project-line">
                <div className="project-name">
                  <button
                    className="twisty"
                    disabled={!!term}
                    aria-expanded={open}
                    aria-label={(open ? "Collapse " : "Expand ") + g.name}
                    onClick={() =>
                      toggle(
                        open
                          ? expanded.filter((k) => k !== g.key)
                          : [...expanded, g.key],
                      )
                    }
                  >
                    {open ? (
                      <ChevronDown size={16} />
                    ) : (
                      <ChevronRight size={16} />
                    )}
                  </button>
                  <button onClick={() => select(g)}>
                    <FolderGit2 size={19} />
                    <span>
                      <b>{g.name}</b>
                      <small title={path}>{path}</small>
                    </span>
                  </button>
                </div>
                <button onClick={() => select(g, undefined, "Branches")}>
                  <span>
                    {label(g.branches.length, "branch")}
                    <small>
                      {label(
                        g.rows.filter((r) => r.state !== "Bare").length,
                        "worktree",
                      )}
                    </small>
                  </span>
                </button>
                <button
                  onClick={() =>
                    select(
                      g,
                      g.rows.find((r) => r.files?.length),
                      count ? "Conflicts" : "Changes",
                    )
                  }
                  className={
                    count
                      ? "danger"
                      : changes
                        ? "dirty"
                        : unknown
                          ? ""
                          : "clean"
                  }
                >
                  {count
                    ? label(count, "conflict")
                    : changes
                      ? label(changes, "file")
                      : g.cached
                        ? "Refreshing"
                        : unknown
                          ? "Partial"
                          : "Clean"}
                </button>
                <button
                  onClick={() => select(g, undefined, "Git graph")}
                  title={date(time)}
                >
                  <span>
                    {ago(time, now)}
                    <small>{label(g.commits, "commit")}</small>
                  </span>
                </button>
                <button onClick={() => select(g, undefined, "Storage")}>
                  {size == null ? "—" : bytes(size) + (scan?.errors ? "*" : "")}
                </button>
              </div>
              {open &&
                g.rows.map((r) => {
                  const branch = g.branches.find((b) => b.name === r.branch),
                    n = scan?.trees[r.id]?.size;
                  return (
                    <button
                      key={r.path}
                      disabled={!r.id}
                      className="project-line child"
                      aria-pressed={!!r.id && active === r.id}
                      onClick={() => select(g, r)}
                    >
                      <span>
                        <b>
                          <GitBranch size={13} /> {r.name}
                        </b>
                        <small title={r.path}>
                          {r.main ? "Main · " : ""}
                          {r.agent && r.agent + " · "}
                          {r.path}
                        </small>
                      </span>
                      <span>
                        {r.branch || r.head.slice(0, 8) || "—"}
                        <small>
                          {branch?.tracking
                            ? "↑ " +
                              branch.tracking[0] +
                              " ↓ " +
                              branch.tracking[1]
                            : "No upstream"}
                        </small>
                      </span>
                      <span>
                        {status(r)} {r.files?.length || ""}
                      </span>
                      <span title={r.tip}>
                        {ago(latest(g, r), now)}
                        <small>{r.tip || r.head.slice(0, 8)}</small>
                      </span>
                      <span>{n == null ? "—" : bytes(n)}</span>
                    </button>
                  );
                })}
            </div>
          );
        })}
        {!list.length && <p>No matching projects.</p>}
      </div>
    </div>
  );
}
function conflicts(g: Group) {
  return (
    g.rows.filter((r) => status(r) === "Conflict").length +
    (g.predictions?.filter((p) => p.state === "conflict").length ?? 0)
  );
}
export function Topology({
  group: g,
  scan,
  select,
}: {
  group: Group;
  scan: Scan | undefined;
  select: Select;
}) {
  const dialog = useRef<HTMLDialogElement>(null);
  const [zoom, scale] = useState(1),
    [saves, setSaves] = useState<Version[]>([]);
  useEffect(() => {
    let live = true;
    if (g.project)
      void call<Version[]>({ op: "versions" })
        .then((list) => {
          if (live) setSaves(list.filter((v) => v.project === g.project));
        })
        .catch(() => {
          if (live) setSaves([]);
        });
    return () => {
      live = false;
    };
  }, [g.project]);
  const free = g.branches.filter(
    (b) => !g.rows.some((r) => r.branch === b.name),
  );
  const chart = (
    <div className="topology" style={{ zoom }}>
      <b>
        <GitFork size={16} />
        {g.name} · {label(g.branches.length, "branch")}
      </b>
      <div>
        {g.rows.map((r) => (
          <div key={r.path}>
            <button disabled={!r.id} onClick={() => select(g, r)}>
              <b>{r.name}</b>
              <small>
                {r.main
                  ? "Main checkout"
                  : r.branch.startsWith("combined/")
                    ? "Combination"
                    : "Linked checkout"}
              </small>
              <code>
                {r.branch || "Detached"} · {r.head.slice(0, 8)}
              </code>
              <small>
                {status(r)} · {r.files?.length ?? "—"} files ·{" "}
                {scan?.trees[r.id] ? bytes(scan.trees[r.id]!.size) : "—"}
              </small>
            </button>
            {saves
              .filter((s) => s.project === g.project && s.base === r.head)
              .map((s) => (
                <button
                  className="save-point"
                  key={s.key}
                  onClick={() => select(g, r, "Time Machine")}
                >
                  Local save · {s.label}
                  <small>{date(s.time)}</small>
                </button>
              ))}
            {r.id &&
              overlaps(g, r)
                .filter((o) => o.files.length)
                .map((o) => (
                  <button
                    key={o.q.path}
                    onClick={() => select(g, r, "Conflicts")}
                  >
                    <GitMerge size={14} />
                    {o.files.length} shared paths with {o.q.name}
                  </button>
                ))}
          </div>
        ))}
      </div>
      <p>
        {saves
          .filter(
            (s) =>
              s.project === g.project && !g.rows.some((r) => s.base === r.head),
          )
          .map((s) => (
            <button
              className="save-point"
              key={s.key}
              onClick={() => select(g, undefined, "Time Machine")}
            >
              Local save · {s.label} · {s.base.slice(0, 8)}
            </button>
          ))}
      </p>
      <p>
        Branches without a checkout ·{" "}
        {free.map((b) => b.name).join(", ") || "None"}
      </p>
    </div>
  );
  const controls = (
    <div className="tools">
      <button
        aria-label="Zoom out"
        onClick={() => scale(Math.max(0.5, zoom - 0.1))}
      >
        −
      </button>
      <button
        onClick={(e) => {
          const parent = e.currentTarget.parentElement?.parentElement;
          const el = parent?.querySelector(".topology");
          if (el)
            scale(
              Math.max(
                0.3,
                Math.min(1, (zoom * el.clientWidth) / el.scrollWidth),
              ),
            );
        }}
      >
        Fit
      </button>
      <button onClick={() => scale(1)}>{Math.round(zoom * 100)}%</button>
      <button
        aria-label="Zoom in"
        onClick={() => scale(Math.min(2, zoom + 0.1))}
      >
        +
      </button>
    </div>
  );
  return (
    <div>
      {controls}
      <button onClick={() => dialog.current?.showModal()}>Expand graph</button>
      {chart}
      <dialog
        className="expanded-graph"
        ref={dialog}
        aria-label="Expanded project graph"
      >
        <button onClick={() => dialog.current?.close()}>
          Return to selection
        </button>
        {controls}
        {chart}
      </dialog>
    </div>
  );
}
