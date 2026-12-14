import { useCallback, useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { bytes, call, date, type Group } from "./workspaces";
export type Snapshot = {
  base: string;
  name: string;
  project: string;
  files: Record<string, { hash: string; bytes: number; executable: boolean }>;
  deleted: string[];
  excluded: string[];
};
export type Version = {
  key: string;
  time: number;
  label: string;
  name: string;
  project: string;
  base: string;
  working: boolean;
  pinned: boolean;
  count: number;
  excluded: number;
};
type Review = { snapshot: Snapshot; review: string; untracked: string[] };
export function WorkspacePicker({
  groups,
  id,
  choose,
}: {
  groups: Group[];
  id: string;
  choose: (id: string) => void;
}) {
  return (
    <select
      aria-label="Project checkout"
      value={id}
      onChange={(e) => choose(e.target.value)}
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
  );
}
export function TimeMachine({
  id = "",
  locked = false,
}: {
  id?: string;
  locked?: boolean;
}) {
  const [versions, setList] = useState<Version[]>([]),
    [status, report] = useState(""),
    [busy, wait] = useState(false),
    [review, setReview] = useState<Review>(),
    [include, pick] = useState<string[]>([]),
    [label, name] = useState(""),
    [limit, setLimit] = useState(512),
    [saved, select] = useState<{ key: string; s: Snapshot }>(),
    [selected, choose] = useState<string[]>([]),
    [baseline, protect] = useState("");
  const refresh = useCallback(
    async () => setList(await call<Version[]>({ op: "versions" })),
    [],
  );
  const run = useCallback(
    async (job: () => Promise<string>) => {
      wait(true);
      report("");
      try {
        report(await job());
        await refresh();
      } catch (e) {
        report((e as Error).message);
        protect("");
      } finally {
        wait(false);
      }
    },
    [refresh],
  );
  useEffect(() => {
    void Promise.resolve()
      .then(refresh)
      .catch((e) => report(e.message));
  }, [refresh]);
  const inspect = async (list: string[]) => {
    const data = await call<Review>({ op: "reviewVersion", id, include: list });
    setReview(data);
    pick(list);
    return "";
  };
  function save(auto: boolean) {
    if (!review) return;
    void run(async () => {
      await call({
        op: "saveVersion",
        id,
        include,
        review: review.review,
        label: label.trim() || (auto ? "Session baseline" : "Manual save"),
        limit,
      });
      if (auto) protect(review.review);
      name("");
      return "Version saved · " + new Date().toLocaleTimeString();
    });
  }
  useEffect(() => {
    if (!baseline) return;
    let alive = true,
      running = false;
    async function checkpoint() {
      if (running) return;
      running = true;
      try {
        const current = await call<Review>({
          op: "reviewVersion",
          id,
          include,
        });
        if (alive && current.review !== baseline) {
          await call({
            op: "saveVersion",
            id,
            include,
            review: current.review,
            label: "Automatic checkpoint",
            limit,
          });
          if (alive) {
            setReview(current);
            protect(current.review);
            report("Last checkpoint · " + new Date().toLocaleTimeString());
            await refresh();
          }
        }
      } catch (e) {
        if (alive) {
          protect("");
          report("Protection paused · " + (e as Error).message);
        }
      } finally {
        running = false;
      }
    }
    let timer = 0;
    const unlisten = listen<{ ids: string[] }>("changed", ({ payload }) => {
      if (payload.ids.includes(id)) {
        clearTimeout(timer);
        timer = window.setTimeout(() => void checkpoint(), 5000);
      }
    });
    const interval = setInterval(() => void checkpoint(), 120000);
    return () => {
      alive = false;
      clearInterval(interval);
      clearTimeout(timer);
      void unlisten.then((f) => f());
    };
  }, [baseline, id, include, limit, refresh]);
  const toggle = (list: string[], p: string) =>
    list.includes(p) ? list.filter((v) => v !== p) : [...list, p];
  const current = review?.snapshot;
  return (
    <div className="versions">
      {id && !locked && (
        <>
          <h2>Save a version</h2>
          <p>
            Captures working files including staged and unstaged edits. Choose
            any untracked files below. Ignored, generated, linked, large and
            likely secret files are skipped. Review carefully, secrets can be
            missed. Git staging and external services aren’t saved.
          </p>
          <div className="tools">
            <button
              disabled={busy || !!baseline}
              onClick={() => void run(() => inspect(include))}
            >
              Review files
            </button>
            <label>
              Storage limit{" "}
              <select
                disabled={!!baseline}
                value={limit}
                onChange={(e) => setLimit(+e.target.value)}
              >
                {[64, 512, 1024, 4096].map((n) => (
                  <option key={n} value={n}>
                    {n} MiB
                  </option>
                ))}
              </select>
            </label>
          </div>
          {review && (
            <>
              <details>
                <summary>
                  {Object.keys(review.snapshot.files).length} files ·{" "}
                  {review.snapshot.deleted.length} deleted ·{" "}
                  {review.snapshot.excluded.length} excluded
                </summary>
                {review.untracked.map((p) => (
                  <div key={p}>
                    <label>
                      <input
                        disabled={busy || !!baseline}
                        type="checkbox"
                        checked={include.includes(p)}
                        onChange={() =>
                          void run(() => inspect(toggle(include, p)))
                        }
                      />{" "}
                      Include {p}
                    </label>
                  </div>
                ))}
                {review.snapshot.excluded.map((p) => (
                  <p key={p}>Excluded · {p}</p>
                ))}
                {review.snapshot.deleted.map((p) => (
                  <p key={p}>Deleted · {p}</p>
                ))}
                {Object.entries(review.snapshot.files).map(([p, e]) => (
                  <p key={p}>
                    {p} · {bytes(e.bytes)}
                  </p>
                ))}
              </details>
              <div className="tools">
                <input
                  aria-label="Version name"
                  placeholder="Optional version name"
                  value={label}
                  onChange={(e) => name(e.target.value)}
                />
                <button
                  className="primary"
                  disabled={busy}
                  onClick={() => save(false)}
                >
                  Save version
                </button>
                <button
                  disabled={busy}
                  onClick={() => (baseline ? protect("") : save(true))}
                >
                  {baseline ? "Stop protection" : "Protect this session"}
                </button>
              </div>
              <p>
                {baseline ? "Protection on" : "Protection off"} · Saves a
                baseline and changes after five quiet seconds. Rechecks every
                two minutes while this checkout stays open here.
              </p>
            </>
          )}
        </>
      )}
      <p role="status">{busy ? "Working…" : status}</p>
      <h2>Saved versions</h2>
      <p>
        Local saves remain after removing a location. Export copies captured
        files to an empty folder.
      </p>
      {!versions.length && <p>No saved versions found.</p>}
      {versions.map((v) => (
        <div key={v.key} className="version-row">
          <strong>
            {v.name} · {v.label}
          </strong>{" "}
          {v.working ? "· Marked working" : ""} {v.pinned ? "· Pinned" : ""}
          <p>
            {date(v.time)} · {v.base.slice(0, 9)} · {v.count} files ·{" "}
            {v.excluded} excluded · Checks not run
          </p>
          <div className="tools">
            <button
              disabled={busy}
              onClick={() =>
                void run(async () => {
                  await call({ op: "exportVersion", key: v.key });
                  return "Export complete";
                })
              }
            >
              Export saved files
            </button>
            {!locked && (
              <>
                <button
                  disabled={busy}
                  onClick={() =>
                    void run(async () => {
                      const s = await call<Snapshot>({
                        op: "savedVersion",
                        key: v.key,
                      });
                      select({ key: v.key, s });
                      choose([]);
                      if (id) await inspect([]);
                      return "Captured bytes verified";
                    })
                  }
                >
                  Review version
                </button>
                {(["working", "pin", "remove"] as const).map((action) => (
                  <button
                    key={action}
                    disabled={busy || (action === "remove" && v.pinned)}
                    onClick={() =>
                      void run(async () => {
                        await call({ op: "markVersion", key: v.key, action });
                        return "Updated";
                      })
                    }
                  >
                    {action === "working"
                      ? v.working
                        ? "Clear working label"
                        : "Mark as working"
                      : action === "pin"
                        ? v.pinned
                          ? "Unpin"
                          : "Pin"
                        : "Remove save"}
                  </button>
                ))}
              </>
            )}
          </div>
          {saved?.key === v.key && (
            <>
              <p>
                Choose changes to layer over a copy of the current tracked
                files. The original stays untouched.
              </p>
              {current?.project !== v.project ? (
                <p>Open the matching project for selective recovery.</p>
              ) : (
                <>
                  {[...Object.keys(saved.s.files), ...saved.s.deleted].map(
                    (p) => (
                      <div key={p}>
                        <label>
                          <input
                            type="checkbox"
                            checked={selected.includes(p)}
                            onChange={() => choose(toggle(selected, p))}
                          />{" "}
                          {p} ·{" "}
                          {!saved.s.files[p]
                            ? "Remove from copy"
                            : !current.files[p]
                              ? "Add"
                              : saved.s.files[p]?.hash ===
                                  current.files[p]?.hash
                                ? "Same"
                                : "Replace in copy"}
                        </label>
                      </div>
                    ),
                  )}
                  <button
                    disabled={!selected.length || busy || !!include.length}
                    onClick={() =>
                      void run(async () => {
                        await call({
                          op: "recover",
                          id,
                          key: v.key,
                          selected,
                          review: review!.review,
                        });
                        return "Recovery copy written";
                      })
                    }
                  >
                    Create recovery copy
                  </button>
                </>
              )}
            </>
          )}
        </div>
      ))}
    </div>
  );
}
