import { Icon, type IconName } from "@/components/ui/Icon";
import { Card, PanelTitle } from "@/components/ui/panel";
import {
  bytes,
  date,
  type Inventory,
  type Row,
  type Scan,
} from "@/features/workspaces";
import { Repositories } from "@/features/repositories/Repositories";
import { StorageUsage } from "@/features/storage/StorageUsage";
import type { View } from "@/features/navigation/Navigation";
import { useEffect, useState } from "react";
import type { Version } from "../TimeMachine";
import { call } from "../workspaces";
import { ago, generatedBytes } from "./metrics";

export const agents = [
  "Claude Code",
  "Cursor",
  "Codex",
  "Antigravity",
] as const;
export function Timeline({
  data,
  now,
  compact = false,
}: {
  data: Inventory;
  now: number;
  compact?: boolean;
}) {
  return (
    <div className="timeline">
      {!data.activity.length && <p>No local changes observed this session.</p>}
      {data.activity.slice(0, compact ? 4 : undefined).map((v, i) => (
        <div key={i} className="event">
          <Icon name="commit" />
          <b>Change detected</b>
          <span title={v.name}>{v.name}</span>
          <time title={date(v.time)}>
            {compact ? ago(v.time, now) : date(v.time)}
          </time>
        </div>
      ))}
    </div>
  );
}
export function Overview({
  data,
  scan,
  now,
  busy,
  recommended,
  open,
  scanStorage,
}: {
  data: Inventory;
  scan: Scan | undefined;
  now: number;
  busy: string;
  recommended: (row: Row) => boolean;
  open: (v: View, key?: string, filter?: string, agent?: string) => void;
  scanStorage: () => void;
}) {
  const { groups } = data,
    rows = groups.flatMap((g) => g.rows).filter((r) => r.state !== "Bare");
  const [project, setProject] = useState("");
  const active =
    groups.find((g) => g.key === project) ??
    groups.find((g) => g.rows.some((r) => r.id));
  const [latest, setLatest] = useState<Version>();
  useEffect(() => {
    if (!active?.project) return;
    let live = true;
    void call<Version[]>({ op: "versions" })
      .then((list) => {
        if (live) setLatest(list.find((v) => v.project === active.project));
      })
      .catch(() => {
        if (live) setLatest(undefined);
      });
    return () => {
      live = false;
    };
  }, [active?.project]);
  const candidates = rows.filter(recommended).length;
  const total = scan
    ? Object.values(scan.trees).reduce((sum, t) => sum + t.size, scan.shared)
    : undefined;
  const generated = scan
    ? rows.reduce((sum, r) => sum + generatedBytes(scan.trees[r.id]), 0)
    : undefined;
  const stats: [IconName, string, number | string, View, string?][] = [
    ["layers", "Repositories", groups.length, "Repositories"],
    ["Branches", "Worktrees", rows.length, "Worktrees"],
    [
      "code",
      "With Changes",
      rows.some((r) => r.state === "Refreshing")
        ? "—"
        : rows.filter((r) => r.files?.length).length,
      "Worktrees",
      "Modified",
    ],
    [
      "disk",
      "Total Storage",
      total === undefined
        ? "Unscanned"
        : bytes(total) + (scan?.errors ? "*" : ""),
      "Storage",
    ],
    ["leaf", "Review Candidates", candidates, "Cleanup", "Review candidates"],
  ];
  const suggestions: [
    IconName,
    string,
    string,
    number | string,
    View,
    string?,
  ][] = [
    [
      "trash",
      "Review merged worktrees",
      "Inactive, clean worktrees with tracked branches",
      candidates,
      "Cleanup",
      "Review candidates",
    ],
    [
      "layers",
      "Check stale registrations",
      "Missing worktrees marked prunable by Git",
      rows.filter((r) => r.prune).length,
      "Cleanup",
      "Prunable",
    ],
    [
      "package",
      "Inspect generated folders",
      "Dependencies, builds and caches in the scan tree",
      generated === undefined
        ? "Scan"
        : bytes(generated) + (scan?.errors ? "*" : ""),
      "Storage",
    ],
  ];
  return (
    <div className="overview">
      <div className="pro-actions tools">
        {active && (
          <>
            <select
              aria-label="Quick actions project"
              value={active.key}
              onChange={(e) => setProject(e.target.value)}
            >
              {groups
                .filter((g) => g.rows.some((r) => r.id))
                .map((g) => (
                  <option key={g.key} value={g.key}>
                    {g.name} · {g.rows.find((r) => r.id)?.branch}
                  </option>
                ))}
            </select>
            <button
              className="primary"
              onClick={() => open("Time Machine", active.key)}
            >
              <Icon name="Time Machine" size={16} /> Save version
            </button>
            {active.rows.some((r) => r.id && r.head) && (
              <button onClick={() => open("Playground", active.key)}>
                New experiment
              </button>
            )}
            {active.rows.filter((r) => r.id && r.branch).length > 1 && (
              <button onClick={() => open("Merge Studio", active.key)}>
                Continue review
              </button>
            )}
          </>
        )}
        <button onClick={() => open("Activity")}>Activity</button>
        {active && latest && latest.project === active.project && (
          <button onClick={() => open("Time Machine", active.key)}>
            Latest save · {latest.label} · {date(latest.time)}
          </button>
        )}
      </div>
      <div className="stats">
        {stats.map(([icon, label, value, v, filter]) => (
          <button
            key={label}
            className="panel"
            onClick={() => open(v, "", filter)}
          >
            <span>
              <Icon name={icon} size={28} />
            </span>
            <span>
              <strong>{value}</strong>
              {label}
            </span>
          </button>
        ))}
      </div>
      <div className="columns">
        <div className="stack">
          <Repositories groups={groups} scan={scan} now={now} open={open} />
          <Card className="agents">
            <PanelTitle title="Coding Agents" icon="agents">
              <button onClick={() => open("Worktrees", "", "All", "Unknown")}>
                Unknown · {rows.filter((r) => !r.agent).length}{" "}
                <Icon name="arrow" size={15} />
              </button>
            </PanelTitle>
            <div className="agent-grid">
              {agents.map((name) => {
                const n = rows.filter((r) => r.agent === name).length;
                return (
                  <button
                    key={name}
                    onClick={() => open("Worktrees", "", "All", name)}
                  >
                    <Icon name={name} size={26} />
                    <span>
                      <b>{name === "Claude Code" ? "Claude" : name}</b>
                      <small>
                        {n} worktree{n === 1 ? "" : "s"}
                      </small>
                    </span>
                    <progress
                      value={n}
                      max={rows.length || 1}
                      aria-label={name}
                    />
                  </button>
                );
              })}
            </div>
          </Card>
          <Card className="recent">
            <PanelTitle icon="Activity" title="Recent Activity">
              <button onClick={() => open("Activity")}>
                View All <Icon name="arrow" size={16} />
              </button>
            </PanelTitle>
            <Timeline data={data} now={now} compact />
          </Card>
        </div>
        <div className="stack">
          <StorageUsage
            groups={groups}
            scan={scan}
            busy={busy}
            {...(rows.some((r) => r.id) ? { onScan: scanStorage } : {})}
          />
          <Card className="suggestions">
            <PanelTitle icon="Cleanup" title="Cleanup Suggestions">
              <button onClick={() => open("Cleanup")}>
                Review All <Icon name="arrow" size={16} />
              </button>
            </PanelTitle>
            {suggestions.map(([icon, title, detail, value, view, filter]) => (
              <button
                className="suggestion"
                key={title}
                onClick={() => {
                  if (
                    icon === "package" &&
                    !scan &&
                    rows.some((r) => r.id) &&
                    !busy
                  )
                    scanStorage();
                  else open(view, "", filter);
                }}
              >
                <Icon name={icon} size={24} />
                <span>
                  <b>{title}</b>
                  <small>{detail}</small>
                </span>
                <strong>{value}</strong>
              </button>
            ))}
          </Card>
        </div>
      </div>
    </div>
  );
}
