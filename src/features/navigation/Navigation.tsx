import { Icon } from "@/components/ui/Icon";
import { version } from "../../../package.json";
import { useState } from "react";
import type { Inventory } from "@/features/workspaces";
export const primary = [
  "Overview",
  "Projects",
  "Time Machine",
  "Playground",
  "Merge Studio",
  "Storage",
  "Settings",
] as const;
export const views = [
  ...primary,
  "Activity",
  "Conflicts",
  "Changes",
  "Worktrees",
  "Branches",
  "Git graph",
  "Cleanup",
  "Stashes",
  "Repositories",
] as const;
export type View = (typeof views)[number];
export const descriptions: Record<View, string> = {
  "Time Machine": "Save working files and recover them in a separate copy.",
  Playground: "Try a change in a separate worktree.",
  "Merge Studio": "Review changes and combine them in a separate draft.",
  Projects: "Repositories and their local worktrees.",
  Changes: "Staged, unstaged and untracked files.",
  Conflicts: "Unresolved merges, predictions and shared paths.",
  Overview: "Your Git workspace at a glance.",
  Repositories: "Local projects and their linked worktrees.",
  Worktrees: "Inspect changes across parallel checkouts.",
  Storage: "Logical sizes from your last local scan.",
  Cleanup: "Review inactive worktrees and stale registrations.",
  Branches: "Compare local branches with the base and upstream.",
  "Git graph": "Explore commit history and merge parents.",
  Stashes: "Inspect saved changes in the selected repository.",
  Activity: "Local changes observed during this session.",
  Settings: "Customize your workspace and manage trusted locations.",
};
export const shortcut = /Mac/.test(navigator.platform) ? "⌘" : "Ctrl+";
export function Navigation({
  view,
  navigate,
  data,
}: {
  view: View;
  navigate: (v: View) => void;
  data: Inventory | undefined;
}) {
  const current =
    view === "Activity"
      ? "Overview"
      : view === "Conflicts"
        ? "Merge Studio"
        : view === "Cleanup"
          ? "Storage"
          : (primary.find((p) => p === view) ?? "Projects");
  return (
    <aside>
      <div className="brand">
        <span>
          <Icon name="Branches" size={27} />
        </span>
        <strong>Worktree</strong>
        <small>v{version}</small>
      </div>
      <nav aria-label="Workspace navigation">
        {primary.map((v) => (
          <button
            key={v}
            title={v}
            aria-label={v}
            aria-current={current === v ? "page" : undefined}
            onClick={() => navigate(v)}
          >
            <Icon name={v} size={22} />
            <span>{v}</span>
          </button>
        ))}
      </nav>
      <div className="sidebar-art" aria-hidden="true" />
      <div
        className="git-state"
        title={data?.git ? "Git available" : "Check Git installation"}
      >
        <i className={data?.git ? "ok" : ""} />
        <span>
          {!data ? "Checking Git" : data.git ? "Git available" : "Git missing"}
        </span>
        {data?.git && <Icon name="check" size={17} />}
      </div>
    </aside>
  );
}

export function CommandSearch({
  data,
  jump,
}: {
  data: Inventory | undefined;
  jump: (v: View, key?: string, id?: string, branch?: string) => void;
}) {
  const [query, search] = useState("");
  const term = query.trim().toLowerCase();
  const matches = (value: string) => value.toLowerCase().includes(term);
  const results: {
    view: "Worktrees" | "Branches";
    label: string;
    key: string;
    id: string;
    branch: string;
    detail: string;
  }[] = [];
  if (term)
    for (const group of data?.groups ?? []) {
      if (matches(group.name))
        results.push({
          view: "Worktrees" as const,
          label: group.name,
          key: group.key,
          id: "",
          branch: "",
          detail: "Repository",
        });
      for (const r of group.rows)
        if (matches([r.name, r.path, r.branch].join(" ")))
          results.push({
            view: "Worktrees" as const,
            label: group.name + " / " + (r.branch || r.name),
            key: group.key,
            id: r.id,
            branch: "",
            detail: r.path,
          });
      for (const b of group.branches)
        if (matches(b.name))
          results.push({
            view: "Branches" as const,
            label: group.name + " / " + b.name,
            key: group.key,
            id: "",
            branch: b.name,
            detail: "Branch",
          });
      if (results.length >= 60) break;
    }
  const destinations = views.filter((v) => v !== "Repositories" && matches(v));
  return (
    <div className="commands">
      <h2>Search and commands</h2>
      <input
        autoFocus
        aria-label="Search workspace"
        placeholder="Search repositories, branches, worktrees or screens"
        value={query}
        onChange={(e) => search(e.target.value)}
        onKeyDown={(e) => {
          if (e.key !== "Enter" || e.nativeEvent.isComposing) return;
          e.preventDefault();
          const result = results[0];
          if (destinations[0]) jump(destinations[0]);
          else if (result)
            jump(result.view, result.key, result.id, result.branch);
        }}
      />
      {destinations.map((v) => (
        <button className="line" key={v} onClick={() => jump(v)}>
          <Icon name={v} />
          {v}
        </button>
      ))}
      {results.slice(0, 60).map((r, i) => (
        <button
          className="line"
          key={i}
          title={r.detail}
          onClick={() => jump(r.view, r.key, r.id, r.branch)}
        >
          <Icon name={r.view} />
          <b>{r.label}</b>
          <small>{r.detail}</small>
        </button>
      ))}
      {!destinations.length && !results.length && (
        <p>No matching commands or workspaces.</p>
      )}
    </div>
  );
}
