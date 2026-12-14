import { useState } from "react";
import { call, type Group, type Change, type Row } from "../workspaces";
import type { RunnerStatus } from "../Playground";
export type StudioRequest =
  | { kind: "review"; id: string; other: string }
  | {
      kind: "rehearse";
      id: string;
      other: string;
      name: string;
      left: string;
      right: string;
    }
  | { kind: "inspect"; id: string }
  | { kind: "resolve"; id: string; path: string; side: string; token: string }
  | { kind: "commit"; id: string; message: string; token: string }
  | {
      kind: "apply";
      id: string;
      target: string;
      source: string;
      token: string;
    };
type Review = {
  base: string;
  left: string;
  right: string;
  prediction: { state: string; files: string[] };
  sourceEdits: Change[];
  targetEdits: Change[];
  files: string;
};
type Draft = {
  token: string;
  patch: string;
  check: string;
  draft: {
    branch: string;
    result: string | null;
    target: string;
    source: string;
  };
  conflicts: {
    path: string;
    content: null | { sides: string[]; current: string };
  }[];
};
function studio<T>(request: StudioRequest) {
  return call<T>({ op: "studio", request });
}
export function MergeStudio({
  group,
  selected,
  editors,
  refresh,
  preview,
  recover,
  conflicts,
}: {
  group: Group;
  selected: Row;
  editors: string[];
  refresh: () => Promise<unknown>;
  preview: (r: Row) => void;
  recover: () => void;
  conflicts: () => void;
}) {
  const rows = group.rows.filter((r) => r.id && r.branch);
  const main = rows.find((r) => r.main) ?? rows[0];
  const [target, destination] = useState(main?.id ?? ""),
    [source, choose] = useState(
      selected.id !== main?.id
        ? selected.id
        : (rows.find((r) => r.id !== main?.id)?.id ?? ""),
    );
  const [review, show] = useState<Review>(),
    [draft, select] = useState(
      selected.branch.startsWith("combined/") ? selected.id : "",
    ),
    [result, display] = useState<Draft>(),
    [name, setName] = useState(""),
    [message, title] = useState("Combine reviewed changes"),
    [status, report] = useState(""),
    [busy, wait] = useState(false);
  async function run(job: () => Promise<string>) {
    wait(true);
    report("");
    try {
      report(await job());
    } catch (e) {
      report((e as Error).message);
    } finally {
      wait(false);
    }
  }
  async function inspect(id: string) {
    const info = await studio<Draft>({ kind: "inspect", id });
    display(info);
    select(id);
    destination(rows.find((r) => r.branch === info.draft.target)?.id ?? "");
    choose(rows.find((r) => r.branch === info.draft.source)?.id ?? "");
    return "Draft rechecked";
  }
  const options = rows.map((r) => (
    <option key={r.id} value={r.id}>
      {r.branch} · {r.head.slice(0, 8)}
    </option>
  ));
  const current = rows.find((r) => r.id === draft);
  return (
    <div className="versions">
      <h2>Combine two branches</h2>
      <p>
        Rehearsal uses committed changes only. Save local edits in Time Machine
        before continuing. The original stays separate from the draft.
      </p>
      <div className="tools">
        <label>
          Destination{" "}
          <select
            value={target}
            onChange={(e) => {
              destination(e.target.value);
              show(undefined);
              display(undefined);
            }}
          >
            {options}
          </select>
        </label>
        <label>
          Source{" "}
          <select
            value={source}
            onChange={(e) => {
              choose(e.target.value);
              show(undefined);
              display(undefined);
            }}
          >
            <option value="">Choose branch</option>
            {options}
          </select>
        </label>
        <button
          disabled={busy || !source || !target || source === target}
          onClick={() =>
            void run(async () => {
              show(
                await studio<Review>({
                  kind: "review",
                  id: target,
                  other: source,
                }),
              );
              return "";
            })
          }
        >
          Compare commits
        </button>
        <button onClick={conflicts}>All conflicts</button>
      </div>
      {review && (
        <>
          <p>
            Common base · {review.base.slice(0, 12)} · Prediction ·{" "}
            {review.prediction.state}
          </p>
          <p>
            Local edits excluded · {review.targetEdits.length} destination ·{" "}
            {review.sourceEdits.length} source
          </p>
          <pre>
            {review.files}
            {"\n"}
            {review.prediction.files.join("\n")}
          </pre>
          <div className="tools">
            <input
              aria-label="Draft name"
              placeholder="Draft name"
              value={name}
              onChange={(e) => setName(e.target.value)}
            />
            <button
              className="primary"
              disabled={busy || !name}
              onClick={() =>
                void run(async () => {
                  const id = await studio<string>({
                    kind: "rehearse",
                    id: target,
                    other: source,
                    name,
                    left: review.left,
                    right: review.right,
                  });
                  show(undefined);
                  await inspect(id);
                  await refresh();
                  return "Draft created on combined/" + name;
                })
              }
            >
              Rehearse in new worktree
            </button>
          </div>
        </>
      )}
      <h2>Continue review</h2>
      <div className="tools">
        <select
          aria-label="Draft branch"
          value={draft}
          onChange={(e) => {
            select(e.target.value);
            display(undefined);
          }}
        >
          <option value="">Choose draft</option>
          {rows
            .filter((r) => r.branch.startsWith("combined/"))
            .map((r) => (
              <option key={r.id} value={r.id}>
                {r.branch}
              </option>
            ))}
        </select>
        <button
          disabled={busy || !draft}
          onClick={() => void run(() => inspect(draft))}
        >
          Reinspect
        </button>
        {draft &&
          editors.map((value) => (
            <button
              key={value}
              onClick={() =>
                void run(async () => {
                  await call({
                    op: "act",
                    kind: "open",
                    id: draft,
                    value,
                    extra: "",
                  });
                  return "Return here and reinspect after editing.";
                })
              }
            >
              Open {value}
            </button>
          ))}
      </div>
      <p role="status">{busy ? "Checking…" : status}</p>
      {result && (
        <>
          <p>
            {result.draft.branch} · {result.conflicts.length} unresolved ·{" "}
            {result.check}
          </p>
          <details>
            <summary>Local handoff for an agent</summary>
            <pre>
              Review {result.draft.branch} in {current?.path}. Resolve the
              following paths and keep both originals unchanged. Do not push.
              {"\n"}
              {result.conflicts.map((c) => c.path).join("\n")}
            </pre>
          </details>
          {result.conflicts.map((c) => (
            <details key={c.path}>
              <summary>{c.path}</summary>
              {c.content ? (
                <>
                  <div className="merge-panes">
                    {[...c.content.sides, c.content.current].map((v, i) => (
                      <div key={i}>
                        <b>{["Base", "Destination", "Source", "Draft"][i]}</b>
                        <pre>{v}</pre>
                      </div>
                    ))}
                  </div>
                  <div className="tools">
                    {["ours", "theirs", "edited"].map((side, i) => (
                      <button
                        key={side}
                        disabled={busy}
                        onClick={() =>
                          void run(async () => {
                            await studio({
                              kind: "resolve",
                              id: draft,
                              side,
                              path: c.path,
                              token: result.token,
                            });
                            return inspect(draft);
                          })
                        }
                      >
                        {
                          [
                            "Keep destination",
                            "Keep source",
                            "Stage edited result",
                          ][i]
                        }
                      </button>
                    ))}
                  </div>
                </>
              ) : (
                <p>
                  Manual review required. Resolve and stage in your editor, then
                  reinspect.
                </p>
              )}
            </details>
          ))}
          <details open>
            <summary>Result diff · first 200,000 characters</summary>
            <pre>{result.patch || "No tracked changes"}</pre>
          </details>
          <div className="tools">
            {!result.draft.result ? (
              <>
                <input
                  aria-label="Commit message"
                  value={message}
                  onChange={(e) => title(e.target.value)}
                />
                <button
                  className="primary"
                  disabled={busy || !!result.conflicts.length}
                  onClick={() =>
                    void run(async () => {
                      await studio({
                        kind: "commit",
                        id: draft,
                        message,
                        token: result.token,
                      });
                      await inspect(draft);
                      await refresh();
                      return "Saved on " + result.draft.branch;
                    })
                  }
                >
                  Save combined version
                </button>
              </>
            ) : (
              <>
                <button
                  disabled={busy}
                  onClick={() =>
                    void run(async () => {
                      const v = await call<RunnerStatus>({
                        op: "runner",
                        action: "test",
                        id: draft,
                        route: "/",
                      });
                      await inspect(draft);
                      return "Node tests · " + v.status;
                    })
                  }
                >
                  Run Node tests
                </button>
                {current && (
                  <button onClick={() => preview(current)}>
                    Preview result
                  </button>
                )}
                <button
                  className="primary"
                  disabled={
                    busy || result.check !== "Passed" || !target || !source
                  }
                  onClick={() =>
                    void run(async () => {
                      await studio({
                        kind: "apply",
                        id: draft,
                        source,
                        target,
                        token: result.token,
                      });
                      await refresh();
                      display(undefined);
                      return "Applied. Export Before apply from Time Machine to recover the previous checkout.";
                    })
                  }
                >
                  Apply to project
                </button>
              </>
            )}
          </div>
        </>
      )}
      <p>
        Undo keeps later edits intact. Export the “Before apply” version into an
        empty folder.
      </p>
      <button onClick={recover}>Undo applied version in a copy</button>
    </div>
  );
}
