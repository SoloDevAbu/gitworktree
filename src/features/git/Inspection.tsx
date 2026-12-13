import { useState, useEffect, useRef } from "react";
import {
  call,
  date,
  overlaps,
  unmerged,
  type Prediction,
  type Group,
  type Row,
  type Commit,
} from "@/features/workspaces";

import { latest } from "@/features/dashboard/metrics";
import { Graph } from "@/features/Visuals";
interface Side {
  oid: string;
  author: string;
  time: string;
  committer: string;
  committed: string;
  message: string;
  parents: string;
}
interface Details {
  left: Side;
  right?: Side;
  stats: string;
  merge?: Prediction;
  patch: string;
  truncated: boolean;
}
function Summary({ side }: { side: Side }) {
  return (
    <div className="side">
      <code>{side.oid}</code>
      <h3>{side.message}</h3>
      <p>
        {side.author} · {date(side.time)} · committed by {side.committer} ·{" "}
        {date(side.committed)}
      </p>
      <small>Parents · {side.parents || "Root commit"}</small>
    </div>
  );
}
function Patch({ text }: { text: string }) {
  return (
    <>
      {text
        .split(/(?=^diff --(?:git|cc|combined) )/m)
        .filter(Boolean)
        .map((section, i) => {
          const lines = section.split("\n");
          return section.startsWith("diff ") ? (
            <details className="patch" key={i}>
              <summary>{lines.shift()}</summary>
              <pre>
                {lines.map((line, j) => (
                  <span
                    key={j}
                    className={
                      line.startsWith("+")
                        ? "clean"
                        : line.startsWith("-")
                          ? "danger"
                          : line.startsWith("@@")
                            ? "hunk"
                            : ""
                    }
                  >
                    {line}
                    {"\n"}
                  </span>
                ))}
              </pre>
            </details>
          ) : (
            <pre key={i}>{section}</pre>
          );
        })}
    </>
  );
}
function Revision({
  id,
  left,
  right,
  close,
}: {
  id: string;
  left: string;
  right?: string | undefined;
  close: () => void;
}) {
  const [detail, set] = useState<Details>(),
    [error, fail] = useState("");
  useEffect(() => {
    let live = true;
    void call<Details>({ op: "details", id, oid: left, other: right })
      .then((v) => {
        if (live) set(v);
      })
      .catch((e) => {
        if (live) fail(e.message);
      });
    return () => {
      live = false;
    };
  }, [id, left, right]);
  return (
    <div className="revision">
      <button className="close" onClick={close}>
        Close
      </button>
      {!detail ? (
        <p>{error || "Reading changes…"}</p>
      ) : (
        <>
          <Summary side={detail.left} />
          {detail.right && <Summary side={detail.right} />}
          {detail.merge && (
            <p>
              Committed merge ·{" "}
              {detail.merge.state === "conflict"
                ? "Predicted conflict · " + detail.merge.files.join(", ")
                : detail.merge.state === "clean"
                  ? "No conflict predicted"
                  : "Unable to predict"}
            </p>
          )}
          <h3>Changes · additions / deletions</h3>
          <pre>{detail.stats || "No file changes"}</pre>
          <Patch text={detail.patch} />
          {detail.truncated && <p>Large patch truncated.</p>}
        </>
      )}
    </div>
  );
}
export function History({ id, group: g }: { id: string; group: Group }) {
  const [query, search] = useState(""),
    [tip, filter] = useState(""),
    [log, set] = useState<Commit[]>([]),
    [more, next] = useState(false),
    [error, fail] = useState(""),
    [loading, wait] = useState(false);
  const [a, left] = useState(""),
    [b, right] = useState(""),
    [selection, show] = useState<string[]>([]);
  const version = useRef(0);
  const anchor = useRef<HTMLDivElement>(null);
  useEffect(() => {
    const v = ++version.current;
    const timer = setTimeout(() => {
      wait(true);
      next(false);
      fail("");
      set([]);
      void call<Commit[]>({
        op: "history",
        id,
        page: 0,
        query,
        tip: tip || undefined,
      })
        .then((rows) => {
          if (v === version.current) {
            set(rows);
            next(rows.length === 100);
          }
        })
        .catch((e) => {
          if (v === version.current) fail(e.message);
        })
        .finally(() => {
          if (v === version.current) wait(false);
        });
    }, 180);
    return () => {
      clearTimeout(timer);
      version.current = v + 1;
    };
  }, [id, tip, query, g.commits]);
  async function load() {
    const v = version.current;
    wait(true);
    try {
      const rows = await call<Commit[]>({
        op: "history",
        id,
        page: log.length / 100,
        query,
        tip: tip || undefined,
      });
      if (v === version.current) {
        set([...log, ...rows]);
        next(rows.length === 100);
      }
    } catch (e) {
      fail((e as Error).message);
    } finally {
      if (v === version.current) wait(false);
    }
  }
  const refs = [
    ...g.branches,
    ...(g.remotes ?? []),
    ...g.rows
      .filter((r) => r.id && r.head)
      .map((r) => ({ name: "Worktree / " + r.name, oid: r.head })),
  ];
  return (
    <>
      <div className="tools">
        <select
          aria-label="History branch"
          value={tip}
          onChange={(e) => filter(e.target.value)}
        >
          <option value="">
            All refs · {g.commits ?? "—"}{" "}
            {g.commits === 1 ? "commit" : "commits"}
          </option>
          {refs.map((r, i) => (
            <option key={i} value={r.oid}>
              {r.name}
            </option>
          ))}
        </select>
        <input
          type="search"
          placeholder="Search commit messages"
          aria-label="Commit messages"
          value={query}
          onChange={(e) => search(e.target.value)}
        />
      </div>
      <div className="tools">
        {[a, b].map((v, i) => (
          <select
            key={i}
            aria-label={i ? "Compare to" : "Compare from"}
            value={v}
            onChange={(e) => (i ? right : left)(e.target.value)}
          >
            <option value="">{i ? "Compare to…" : "Compare from…"}</option>
            {refs.map((r, j) => (
              <option key={j} value={r.oid}>
                {r.name} · {r.oid.slice(0, 7)}
              </option>
            ))}
            {log.map((c) => (
              <option key={c.id} value={c.id}>
                {c.id.slice(0, 7)} · {c.title}
              </option>
            ))}
          </select>
        ))}
        <button disabled={!a || !b || a === b} onClick={() => show([a, b])}>
          Compare
        </button>
      </div>
      <div ref={anchor} />
      {selection[0] && (
        <Revision
          key={selection.join()}
          id={id}
          left={selection[0]}
          right={selection[1]}
          close={() => show([])}
        />
      )}
      {selection.length === 1 && (
        <div className="tools">
          <button
            onClick={() => {
              left(selection[0]!);
              show([]);
            }}
          >
            Use as start
          </button>
          <button
            onClick={() => {
              right(selection[0]!);
              show([]);
            }}
          >
            Use as end
          </button>
        </div>
      )}
      {error && <p role="alert">{error}</p>}
      <Graph
        commits={log.map((c) => ({
          ...c,
          refs: [
            ...g.rows.filter((r) => r.head === c.id).map((r) => "◆ " + r.name),
            c.refs,
          ]
            .filter(Boolean)
            .join(" · "),
        }))}
        show={(oid) => {
          show([oid]);
          anchor.current?.scrollIntoView({ block: "start" });
        }}
      />
      {loading ? (
        <p>Loading history…</p>
      ) : more ? (
        <button onClick={() => void load()}>Load older commits</button>
      ) : (
        !log.length && !error && <p>No matching commits.</p>
      )}
    </>
  );
}
export function Changes({
  row,
  editors,
  launch,
}: {
  row: Row;
  editors: string[];
  launch: (v: string) => void;
}) {
  const [review, set] = useState<{
      diffs: string[];
      ours?: Side;
      theirs?: Side;
    }>(),
    [error, fail] = useState("");
  useEffect(() => {
    let live = true;
    void call<NonNullable<typeof review>>({ op: "working", id: row.id })
      .then((v) => {
        if (live) set(v);
      })
      .catch((e) => {
        if (live) fail(e.message);
      });
    return () => {
      live = false;
    };
  }, [row]);
  return (
    <>
      <p className="path">{row.path}</p>
      <div className="tools">
        {["Explorer", "Terminal", ...editors].map((e) => (
          <button key={e} onClick={() => launch(e)}>
            Open {e}
          </button>
        ))}
      </div>
      {["Unresolved", "Staged", "Unstaged", "Untracked"].map((name, i) => {
        const files = row.files?.filter((f) =>
          unmerged(f.code)
            ? i === 0
            : f.code === "??"
              ? i === 3
              : (i === 1 || i === 2) && f.code[i - 1] !== " ",
        );
        return files?.length ? (
          <div key={name}>
            <h3>
              {name} · {files.length}
            </h3>
            {files.map((f) => (
              <p key={f.file}>
                <code>{f.code}</code> {f.old && f.old + " → "}
                {f.file}
              </p>
            ))}
          </div>
        ) : null;
      })}
      {!row.files?.length && (
        <p>{row.files ? "Working tree clean" : "Status unavailable"}</p>
      )}
      {error && <p>{error}</p>}
      {review?.theirs && (
        <>
          {review.ours && <Summary side={review.ours} />}
          <Summary side={review.theirs} />
        </>
      )}
      {review?.diffs.map(
        (text, i) =>
          text && (
            <div key={i}>
              <h3>{i ? "Working changes" : "Index changes"}</h3>
              <Patch text={text} />
              {text.length >= 150000 && <p>Large patch truncated.</p>}
            </div>
          ),
      )}
    </>
  );
}
export function Conflicts({
  groups,
  onOpen,
}: {
  groups: Group[];
  onOpen: (g: Group, r: Row) => void;
}) {
  const [selected, show] = useState<Prediction>();
  return (
    <div className="panel">
      <p>
        Predictions use committed revisions only. Shared paths include local
        edits and available changes since the base. Open Changes to inspect
        unresolved files in your editor.
      </p>
      {groups.map((g) => {
        const rows = g.rows.filter((r) => r.id),
          issues = rows.filter((r) => r.files?.some((f) => unmerged(f.code)));
        const pairs = rows.flatMap((r, i) =>
          overlaps(g, r)
            .filter((o) => o.files.length && rows.indexOf(o.q) > i)
            .map((o) => ({ ...o, r })),
        );
        const predictions =
          g.predictions?.filter((p) => p.state !== "clean") ?? [];
        return (
          <div className="conflict-group" key={g.key}>
            <h2>{g.name}</h2>
            {issues.map((r) => (
              <button className="line" key={r.id} onClick={() => onOpen(g, r)}>
                <b className="danger">Unresolved · {r.name}</b>
                {r.files
                  ?.filter((f) => unmerged(f.code))
                  .map((f) => f.file)
                  .join(", ")}
              </button>
            ))}
            {predictions.map((p) => (
              <div key={p.left + p.right}>
                <button className="line" onClick={() => show(p)}>
                  <b>
                    {p.state === "unknown"
                      ? "Analysis unavailable"
                      : "Predicted conflict"}{" "}
                    · {p.a} ↔ {p.b}
                  </b>
                  {p.files.join(", ")}
                </button>
                {selected === p && rows[0] && (
                  <>
                    <div className="tools">
                      {rows
                        .filter((r) => r.head === p.left || r.head === p.right)
                        .map((r) => (
                          <button key={r.id} onClick={() => onOpen(g, r)}>
                            Inspect {r.name}
                          </button>
                        ))}
                    </div>
                    <Revision
                      id={rows[0].id}
                      left={p.left}
                      right={p.right}
                      close={() => show(undefined)}
                    />
                  </>
                )}
              </div>
            ))}
            {pairs.map(({ q, r, files }) => (
              <div key={q.id + r.id}>
                <p>Overlapping paths · {files.join(", ")}</p>
                {[r, q].map((t) => (
                  <button key={t.id} onClick={() => onOpen(g, t)}>
                    {t.name} · {date(latest(g, t))}
                  </button>
                ))}
              </div>
            ))}
            {!issues.length && !predictions.length && !pairs.length && (
              <p>No conflicts found in checked changes.</p>
            )}
            {(!g.baseOid || g.rows.some((r) => !r.files || !r.committed)) && (
              <p>
                Incomplete coverage · check the base and location permissions.
              </p>
            )}
          </div>
        );
      })}
    </div>
  );
}
