import { useState, useRef, useCallback, useEffect } from "react";
import { listen } from "@tauri-apps/api/event";
import { invoke } from "@tauri-apps/api/core";
import {
  call,
  type Group,
  type Inventory,
  type Proposal,
  type Scan,
  type Scope,
} from "@/features/workspaces";
import { Icon } from "@/components/ui/Icon";

const options: [Scope, string, string][] = [
  ["home", "My user account", "Projects anywhere in your home folder"],
  ["profile", "Specific user", "Choose an accessible profile folder"],
  ["users", "All users", "Search the local profiles directory"],
  ["computer", "Entire computer", "Search all local fixed drives"],
  [
    "folders",
    "Selected folders",
    "Pick one or more projects or parent folders",
  ],
];
export function Locations({
  initialScope = "home",
  first,
  onSave,
}: {
  initialScope?: Scope;
  first: boolean;
  onSave: (ticket: string, replace: boolean) => void;
}) {
  const [choice, set] = useState<Scope>(initialScope),
    [preview, show] = useState<Proposal>(),
    [busy, wait] = useState(false),
    [error, fail] = useState(""),
    [replace, swap] = useState(false);
  async function propose() {
    wait(true);
    fail("");
    show(undefined);
    try {
      const r = await call<Proposal>({ op: "propose", scope: choice });
      if (r.roots.length || r.denied) show(r);
    } catch (e) {
      fail((e as Error).message);
    } finally {
      wait(false);
    }
  }
  return (
    <div className="locations">
      <h2>{first ? "Find your Git projects" : "Scan locations"}</h2>
      <p>
        Choose where Worktree can look for repositories. Git and disk usage
        analysis stay on this device. Only accessible Git projects are measured.
      </p>
      <div className="scope-list">
        {options.map(([key, name, hint]) => (
          <label key={key}>
            <input
              type="radio"
              name="scope"
              checked={key === choice}
              disabled={busy}
              onChange={() => {
                set(key);
                show(undefined);
                fail("");
              }}
            />
            <span>
              <b>{name}</b>
              <small>{hint}</small>
            </span>
          </label>
        ))}
      </div>
      {!first && (
        <label>
          <input
            type="checkbox"
            checked={replace}
            onChange={(e) => swap(e.target.checked)}
          />{" "}
          Replace existing locations
        </label>
      )}
      {error && <p role="alert">{error}</p>}
      {preview && (
        <div className="scope-preview">
          <b>{replace ? "Replace access with" : "Allow access to"}</b>
          {preview.roots.map((p) => (
            <code key={p}>{p}</code>
          ))}
          {!!preview.denied && (
            <p>
              {preview.denied} unavailable or unsupported locations skipped.
            </p>
          )}
          <p>
            Includes hidden and generated folders. Linked targets and network
            drives are skipped. You can revoke access in Settings.
          </p>
        </div>
      )}
      <div className="tools">
        <button
          disabled={busy}
          className={preview ? "" : "primary"}
          onClick={() => void propose()}
        >
          {choice === "folders" || choice === "profile"
            ? "Choose folders…"
            : "Review locations"}
        </button>
        {!!preview?.roots.length && (
          <button
            className="primary"
            onClick={() => onSave(preview.ticket, replace)}
          >
            Allow and scan
          </button>
        )}
      </div>
    </div>
  );
}
interface Progress {
  phase: string;
  count: number;
  job: number;
  projects?: number;
  worktrees?: number;
  errors?: number;
}
export function useCatalog(fail: (s: string) => void) {
  const [data, set] = useState<Inventory>(),
    [scan, measure] = useState<Scan>(),
    [progress, count] = useState<Progress>(),
    [paused, pause] = useState(false);
  const serial = useRef(0),
    running = useRef(false),
    pending = useRef<string | undefined>(undefined);
  const start = useCallback(
    async function refreshCatalog(
      full = false,
      target?: string,
      storageOnly = false,
      reset = false,
    ) {
      const job = ++serial.current;
      running.current = true;
      pause(false);
      fail("");
      if (reset) {
        set(undefined);
        measure(undefined);
      }
      const active = () => serial.current === job;
      try {
        if (!storageOnly) {
          const current = await call<Inventory>({ op: "refresh" });
          if (!active()) return;
          set(current);
          if (!current.roots.length || !current.git) return;
          count({ phase: "Discovering", count: 0, job });
          const next = await call<Inventory>({
            op: "index",
            full,
            job,
            target,
          });
          if (!active()) return;
          set(next);
          if (
            !next.groups.some((g) =>
              g.rows.some((r) => r.id || r.state === "Bare"),
            )
          ) {
            measure(undefined);
            return;
          }
        }
        count({ phase: "Measuring", count: 0, job });
        const bytes = await call<Scan>({ op: "scan", job, target });
        if (active()) measure(bytes);
      } catch (e) {
        if (active() && (e as { code?: string }).code !== "cancelled")
          fail((e as Error).message ?? String(e));
      } finally {
        if (active()) {
          running.current = false;
          count(undefined);
          if (pending.current) {
            const target = pending.current;
            pending.current = undefined;
            void refreshCatalog(false, target);
          }
        }
      }
    },
    [fail],
  );
  const cancel = useCallback(() => {
    const job = serial.current++;
    running.current = false;
    pending.current = undefined;
    count(undefined);
    pause(true);
    void invoke("cancel_scan", { job });
  }, []);
  useEffect(() => {
    let timer: number | undefined;
    const subs = [
      listen<Progress>("progress", (e) => {
        if (serial.current === e.payload.job && running.current)
          count(e.payload);
      }),
      listen<{ group: Group; job: number }>(
        "project",
        ({ payload: { group, job } }) => {
          if (serial.current !== job || !running.current) return;
          set((prev) =>
            !prev
              ? prev
              : {
                  ...prev,
                  groups: [
                    ...prev.groups.filter((g) => g.key !== group.key),
                    group,
                  ],
                },
          );
        },
      ),
      listen<{ ids: string[]; discover: boolean }>("changed", ({ payload }) => {
        window.clearTimeout(timer);
        const next = payload.discover ? "folders" : payload.ids[0];
        if (next && pending.current !== "folders")
          pending.current =
            pending.current && pending.current !== next ? "known" : next;
        timer = window.setTimeout(() => {
          if (!running.current && pending.current) {
            const target = pending.current;
            pending.current = undefined;
            void start(false, target);
          }
        }, 1000);
      }),
    ];
    let live = true;
    void Promise.all(subs)
      .then(() => {
        if (live) void start();
      })
      .catch(() => {
        if (live) void start();
      });
    return () => {
      live = false;
      window.clearTimeout(timer);
      subs.forEach((p) => void p.then((f) => f()).catch(() => {}));
    };
  }, [start]);
  return { data, scan, measure, progress, start, cancel, paused };
}
export function ScanStatus({
  progress,
  cancel,
}: {
  progress: Progress;
  cancel: () => void;
}) {
  const [seconds, tick] = useState(0);
  useEffect(() => {
    const timer = window.setInterval(() => tick((n) => n + 1), 1000);
    return () => window.clearInterval(timer);
  }, []);
  return (
    <>
      <span role="status">
        {progress.phase} · {progress.count.toLocaleString()}{" "}
        {progress.phase === "Discovering" ? "folders" : "entries"}{" "}
        {progress.projects != null &&
          " · " +
            progress.projects +
            " projects · " +
            progress.worktrees +
            " worktrees · " +
            progress.errors +
            " skipped"}{" "}
        · {seconds}s
      </span>
      <button onClick={cancel}>
        <Icon name="close" size={13} /> Cancel
      </button>
    </>
  );
}
