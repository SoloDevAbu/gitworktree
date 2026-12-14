import { useState, useEffect } from "react";
import { call, type Group, type Row } from "./workspaces";
export type RunnerStatus = { status: string; port?: number };
function Preview({
  row,
  route,
  keep,
  editors,
}: {
  row: Row;
  route: string;
  keep: () => void;
  editors: string[];
}) {
  const [state, set] = useState<RunnerStatus>({ status: "Checking" }),
    [message, report] = useState(""),
    [busy, wait] = useState(false);
  useEffect(() => {
    let active = true,
      timer = 0;
    const check = () =>
      call<RunnerStatus>({
        op: "runner",
        id: row.id,
        action: "status",
        route: "/",
      })
        .then((v) => {
          if (active) {
            set(v);
            if (v.port) timer = window.setTimeout(check, 3000);
          }
        })
        .catch((e) => {
          if (active) {
            set({ status: "Stopped" });
            report(e.message);
          }
        });
    timer = window.setTimeout(check, 0);
    return () => {
      active = false;
      clearTimeout(timer);
    };
  }, [row.id, state.port]);
  async function run(action: string) {
    wait(true);
    report("");
    try {
      const result = await call<RunnerStatus | null>({
        op: "runner",
        id: row.id,
        action,
        route,
      });
      if (action === "test") report("Node tests · " + result?.status);
      else set(result ?? { status: "Stopped" });
    } catch (e) {
      report((e as Error).message);
    } finally {
      wait(false);
    }
  }
  return (
    <div className="version-row">
      <h3>{row.branch || row.name}</h3>
      <p>{row.path}</p>
      <p>
        {row.head.slice(0, 9)} · {row.files?.length ?? "Unknown"} local changes
        · {state.status} {state.port && " · 127.0.0.1:" + state.port}
      </p>
      <div className="tools">
        <button
          disabled={busy}
          onClick={() => void run(state.port ? "stop" : "start")}
        >
          {state.port ? "Stop preview" : "Start preview"}
        </button>
        {state.port && (
          <button
            disabled={busy || state.status !== "Listening"}
            onClick={() => void run("open")}
          >
            Open in browser
          </button>
        )}
        <button disabled={busy} onClick={() => void run("test")}>
          Run Node tests
        </button>
        {editors.map((value) => (
          <button
            key={value}
            onClick={() =>
              void call({
                op: "act",
                kind: "open",
                id: row.id,
                value,
                extra: "",
              }).catch((e) => report(e.message))
            }
          >
            Open {value}
          </button>
        ))}
        <button onClick={keep}>Keep this version</button>
      </div>
      <p role="status">{busy ? "Waiting for approval or process…" : message}</p>
    </div>
  );
}
export function Playground({
  group,
  original,
  keep,
  create,
  cleanup,
  editors,
}: {
  group: Group;
  original: Row;
  keep: (r: Row) => void;
  create: () => void;
  cleanup: () => void;
  editors: string[];
}) {
  const [route, setRoute] = useState("/"),
    [others, choose] = useState(() =>
      group.rows
        .filter((r) => r.id && r.id !== original.id)
        .slice(0, 2)
        .map((r) => r.id),
    );
  return (
    <div className="versions">
      <div className="tools">
        <button className="primary" onClick={create}>
          New experiment
        </button>
        <button onClick={cleanup}>Review cleanup</button>
        <label>
          Route{" "}
          <input value={route} onChange={(e) => setRoute(e.target.value)} />
        </label>
      </div>
      <p>
        Compare the baseline with up to two alternatives in your browser.
        Install Vite or Next.js dependencies separately in each copy. Trusted
        project code can use your files and network. Previews keep running until
        stopped, access ends or the app closes.
      </p>
      {group.rows
        .filter((r) => r.id && r.id !== original.id)
        .map((r) => (
          <label key={r.id}>
            <input
              type="checkbox"
              disabled={others.length >= 2 && !others.includes(r.id)}
              checked={others.includes(r.id)}
              onChange={() =>
                choose(
                  others.includes(r.id)
                    ? others.filter((v) => v !== r.id)
                    : [...others, r.id],
                )
              }
            />{" "}
            {r.branch || r.name}{" "}
          </label>
        ))}
      {[
        original,
        ...group.rows.filter(
          (r) => others.includes(r.id) && r.id !== original.id,
        ),
      ].map((r) => (
        <Preview
          key={r.id}
          row={r}
          route={route}
          keep={() => keep(r)}
          editors={editors}
        />
      ))}
    </div>
  );
}
