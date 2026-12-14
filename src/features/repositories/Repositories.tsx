import { useState } from "react";
import { Icon } from "@/components/ui/Icon";
import { Card, Badge, PanelTitle } from "@/components/ui/panel";
import { bytes, date, type Group, type Scan } from "@/features/workspaces";
import { ago, summarize } from "@/features/dashboard/metrics";
import type { View } from "@/features/navigation/Navigation";
export function Repositories({
  groups,
  scan,
  now,
  open,
  all,
}: {
  groups: Group[];
  scan: Scan | undefined;
  now: number;
  open: (v: View, key?: string) => void;
  all?: boolean;
}) {
  const [query, search] = useState("");
  const [menu, setMenu] = useState("");
  const list = groups
    .filter((g) =>
      (g.name + " " + g.key).toLowerCase().includes(query.toLowerCase()),
    )
    .map((g) => summarize(g, scan))
    .sort(
      (a, b) => b.time - a.time || a.group.name.localeCompare(b.group.name),
    );
  return (
    <Card className="repos">
      <PanelTitle title="Repositories" icon="Repositories">
        {all ? (
          <input
            type="search"
            aria-label="Filter repositories"
            placeholder="Filter repositories"
            value={query}
            onChange={(e) => search(e.target.value)}
          />
        ) : (
          <button onClick={() => open("Repositories")}>
            View All <Icon name="arrow" size={16} />
          </button>
        )}
      </PanelTitle>
      <div className="repo-grid headings">
        <span>Repository</span>
        <span>Worktrees</span>
        <span>Status</span>
        <span>Storage</span>
        <span>Last activity</span>
      </div>
      {list
        .slice(0, all ? list.length : 4)
        .map(({ group: g, time, size, unknown, changes }) => {
          const path = g.rows.find((r) => r.main)?.path ?? g.key;
          return (
            <div className="repo-entry" key={g.key}>
              <button
                className="repo-grid"
                onClick={() => open("Worktrees", g.key)}
                title={path}
              >
                <span className="project">
                  <Icon name="Repositories" size={22} />
                  <span>
                    <b>{g.name}</b>
                    <small className="path" dir="rtl">
                      <bdi>{path}</bdi>
                    </small>
                  </span>
                </span>
                <span className="count">
                  {g.rows.filter((r) => r.state !== "Bare").length}
                </span>
                <Badge tone={changes ? "dirty" : unknown ? "" : "clean"}>
                  {changes
                    ? changes +
                      (changes === 1 ? " change" : " changes") +
                      (unknown ? "+" : "")
                    : unknown
                      ? "Unknown"
                      : "Clean"}
                </Badge>
                <span title="Exclusive logical bytes, including Git metadata">
                  {size === undefined
                    ? "—"
                    : bytes(size) + (scan?.errors ? "*" : "")}
                </span>
                <span title={date(time)}>{ago(time, now)}</span>
              </button>
              <div
                className="repo-actions"
                onBlur={(e) => {
                  if (!e.currentTarget.contains(e.relatedTarget)) setMenu("");
                }}
                onKeyDown={(e) => {
                  if (e.key === "Escape") {
                    setMenu("");
                    e.currentTarget.querySelector("button")?.focus();
                  }
                }}
              >
                <button
                  aria-label={"Actions for " + g.name}
                  aria-expanded={menu === g.key}
                  onClick={() => setMenu(menu === g.key ? "" : g.key)}
                >
                  <Icon name="more" />
                </button>
                {menu === g.key && (
                  <div className="popover">
                    {(
                      ["Worktrees", "Branches", "Git graph", "Stashes"] as const
                    ).map((v) => (
                      <button key={v} onClick={() => open(v, g.key)}>
                        {v}
                      </button>
                    ))}
                  </div>
                )}
              </div>
            </div>
          );
        })}
      {!list.length && (
        <p>
          {query
            ? "No matching repositories."
            : "Choose Add Repository to open a trusted project or a folder of projects. Discovery stays on this device."}
        </p>
      )}
      {!!scan?.errors && <small>* Partial measurement</small>}
    </Card>
  );
}
