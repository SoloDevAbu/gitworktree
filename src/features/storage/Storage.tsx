import { useState } from "react";
import {
  call,
  bytes,
  type Tree,
  type Group,
  type Scan,
} from "@/features/workspaces";
import { Treemap } from "@/features/Visuals";

function tree(name: string, children: Tree[]): Tree {
  return { name, children, size: children.reduce((n, t) => n + t.size, 0) };
}
export function categories(
  groups: Group[],
  scan: Scan,
  scope: string,
  worktree: string,
) {
  const byCategory = new Map<string, Tree[]>();
  for (const g of groups.filter((g) => !scope || g.key === scope)) {
    const parts = new Map<string, Tree[]>();
    const git = scan.trees[g.key];
    if (git && !worktree) parts.set("Git data", [git]);
    for (const row of g.rows) {
      if (worktree && worktree !== row.id) continue;
      const root = scan.trees[row.id];
      if (!root) continue;
      for (const part of root.categories ?? [
        { ...root, name: "Workspace files" },
      ]) {
        const list = parts.get(part.name) ?? [];
        list.push({
          ...part,
          name: row.name + " · " + (row.branch || "Detached"),
        });
        parts.set(part.name, list);
      }
    }
    for (const [name, children] of parts) {
      const list = byCategory.get(name) ?? [];
      list.push(tree(g.name, children));
      byCategory.set(name, list);
    }
  }
  const children = Array.from(byCategory, ([name, projects]) =>
    tree(name, projects),
  );
  if (!scope && !worktree && scan.shared)
    children.push({ name: "Shared links", size: scan.shared });
  return tree(
    worktree ? "Worktree" : scope ? "Project" : "All projects",
    children,
  );
}
interface Review {
  token: string;
  item: { path: string; count: number; bytes: number };
}
export function Storage({
  groups,
  scope,
  initialTree,
  scan,
  busy,
  rescan,
  refresh,
}: {
  groups: Group[];
  scope: string;
  initialTree: string;
  scan: Scan | undefined;
  busy: boolean;
  rescan: () => void;
  refresh: () => Promise<void>;
}) {
  const [project, choose] = useState(scope),
    [worktree, select] = useState(scope ? initialTree : ""),
    [review, set] = useState<Review>(),
    [message, notify] = useState(""),
    [working, wait] = useState(false);
  const root = scan && categories(groups, scan, project, worktree);
  const g = groups.find((g) => g.key === project);
  async function inspect(target: string) {
    wait(true);
    notify("");
    set(undefined);
    try {
      set(await call<Review>({ op: "trashPreview", target }));
    } catch (e) {
      notify("Protected · " + (e as Error).message);
    } finally {
      wait(false);
    }
  }
  async function confirm(token: string) {
    wait(true);
    set(undefined);
    try {
      await call({ op: "trashConfirm", token });
      notify("Moved to system trash. Empty trash to free space.");
      await refresh();
    } catch (e) {
      notify((e as Error).message);
    } finally {
      wait(false);
    }
  }
  return (
    <div className="panel map-panel">
      <div className="tools">
        <select
          aria-label="Storage project"
          value={project}
          onChange={(e) => {
            choose(e.target.value);
            select("");
            set(undefined);
          }}
        >
          <option value="">All projects</option>
          {groups.map((g) => (
            <option key={g.key} value={g.key}>
              {g.name}
            </option>
          ))}
        </select>
        {g && (
          <select
            aria-label="Storage worktree"
            value={worktree}
            onChange={(e) => {
              select(e.target.value);
              set(undefined);
            }}
          >
            <option value="">All worktrees</option>
            {g.rows
              .filter((r) => r.id)
              .map((r) => (
                <option key={r.id} value={r.id}>
                  {r.name} · {r.branch}
                </option>
              ))}
          </select>
        )}
        <button disabled={busy || working} onClick={rescan}>
          {scan ? "Rescan storage" : "Scan storage"}
        </button>
      </div>
      {root && scan ? (
        <>
          <h2>
            {bytes(root.size)} {scan.errors ? "· Partial scan" : ""}
          </h2>
          <p>
            Logical bytes · {scan.count.toLocaleString()} entries checked across
            projects · {scan.errors} unreadable.{" "}
            {project ? "Shared links excluded." : "Shared links counted once."}{" "}
            Select a category to explore its largest folders.
          </p>
          {message && <p role="status">{message}</p>}
          {review && (
            <div className="scope-preview">
              <h3>Review folder cleanup</h3>
              <code>{review.item.path}</code>
              <p>
                {review.item.count} entries · {bytes(review.item.bytes)}{" "}
                estimated after emptying trash. Only this ignored folder will
                move. Tracked files, linked data and nested repositories block
                cleanup.
              </p>
              <button
                disabled={working}
                onClick={() => void confirm(review.token)}
              >
                Move to system trash
              </button>{" "}
              <button onClick={() => set(undefined)}>Cancel</button>
            </div>
          )}
          <Treemap
            key={JSON.stringify([project, worktree, scan.job])}
            root={root}
            review={
              working || busy ? undefined : (target) => void inspect(target)
            }
          />
        </>
      ) : (
        <p>
          {busy ? "Measuring repository files…" : "No measured projects yet."}
        </p>
      )}
    </div>
  );
}
