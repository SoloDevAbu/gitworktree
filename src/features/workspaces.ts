import { invoke } from "@tauri-apps/api/core";
export interface Change {
  code: string;
  file: string;
  old?: string;
}
export type Scope = "home" | "profile" | "users" | "computer" | "folders";
export interface Proposal {
  ticket: string;
  roots: string[];
  denied: number;
}
export interface Prediction {
  left: string;
  right: string;
  files: string[];
  state: "clean" | "conflict" | "unknown";
  a: string;
  b: string;
}
export interface Row {
  tip?: string;
  id: string;
  path: string;
  name: string;
  branch: string;
  head: string;
  main: boolean;
  locked: boolean;
  state: string;
  files: Change[] | null;
  last: number;
  prunable: boolean;
  prune: string | null;
  agent: string | null;
  committed: string[] | null;
}
export interface Branch {
  count?: number;
  name: string;
  oid: string;
  time: string;
  up: string;
  tracking: number[] | null;
  base: number[] | null;
}
export interface Group {
  project?: string | null;
  commits?: number;
  explicitBase?: boolean;
  baseOid?: string;
  cached?: boolean;
  measured?: number;
  predictions?: Prediction[];
  remotes?: { name: string; oid: string }[];
  name: string;
  key: string;
  rows: Row[];
  branches: Branch[];
  base: string;
  fetched: number | null;
}
export interface Inventory {
  complete?: boolean;
  updated?: number;
  groups: Group[];
  roots: string[];
  days: number;
  git: boolean;
  watching: boolean;
  errors: number;
  issues: string[][];
  editors: string[];
  activity: { name: string; time: number }[];
}
export interface Tree {
  categories?: Tree[];
  target?: string;
  owner?: string;
  name: string;
  size: number;
  children?: Tree[];
}
export interface Scan {
  job?: number;
  trees: Record<string, Tree>;
  errors: number;
  shared: number;
  count: number;
}
export interface Commit {
  author: string;
  id: string;
  parents: string[];
  time: string;
  refs: string;
  title: string;
}
export interface Preview {
  token: string;
  items: {
    path: string;
    branch: string;
    metadata: string;
    bytes: number;
    oid: string;
  }[];
  blocked: string[][];
}
export type Access =
  | { state: "welcome" | "clock" | "corrupt" | "expired" }
  | { state: "trial"; end: number; observed: number }
  | { state: "lifetime"; reference: string };
export type AccessRequest =
  { op: "access" | "startTrial" } | { op: "activate"; key: string };
type Request =
  | AccessRequest
  | { op: "studio"; request: import("./git/MergeStudio").StudioRequest }
  | { op: "runner"; id: string; action: string; route: string }
  | { op: "versions" }
  | { op: "exportVersion" | "savedVersion"; key: string }
  | { op: "reviewVersion"; id: string; include: string[] }
  | {
      op: "saveVersion";
      id: string;
      include: string[];
      review: string;
      label: string;
      limit: number;
    }
  | { op: "markVersion"; key: string; action: string }
  | {
      op: "recover";
      key: string;
      id: string;
      selected: string[];
      review: string;
    }
  | { op: "trashPreview"; target: string }
  | { op: "trashConfirm"; token: string }
  | { op: "prune"; key: string }
  | { op: "refresh" | "clear" }
  | { op: "propose"; scope: Scope }
  | { op: "accept"; ticket: string; replace: boolean }
  | { op: "index"; job: number; full: boolean; target?: string | undefined }
  | { op: "scan"; job: number; target?: string | undefined }
  | { op: "settings"; days: number }
  | { op: "getAppearance" }
  | {
      op: "setAppearance";
      appearance: import("./appearance/model").AppearancePreferences;
    }
  | { op: "forget"; index: number }
  | {
      op: "history";
      id: string;
      page: number;
      tip?: string | undefined;
      query?: string;
    }
  | { op: "details"; id: string; oid: string; other?: string | undefined }
  | { op: "working"; id: string }
  | { op: "stashes"; id: string }
  | { op: "compare"; id: string; other: string }
  | { op: "show"; id: string; oid: string }
  | { op: "act"; kind: string; id: string; value: string; extra: string }
  | { op: "preview"; ids: string[] }
  | { op: "confirm"; token: string };
export function call<T>(request: Request) {
  return invoke<T>("workspace", { request }).catch((error: unknown) => {
    if ((error as { code?: string })?.code === "locked")
      window.dispatchEvent(new Event("worktree-locked"));
    throw error;
  });
}
export const bytes = (n: number) =>
  n < 1024
    ? n + " B"
    : n < 1048576
      ? (n / 1024).toFixed(1) + " KB"
      : n < 1073741824
        ? (n / 1048576).toFixed(1) + " MB"
        : (n / 1073741824).toFixed(2) + " GB";
export const date = (v: number | string | undefined | null) =>
  Number(v) ? new Date(Number(v) * 1000).toLocaleString() : "Unknown";
export function relation(b: Branch) {
  if (!b.base) return "Unknown";
  const [a, d] = b.base;
  return !a ? "Merged" : d ? "Diverged" : "Unmerged";
}
// These are review hints only. Rust recomputes eligibility from the filesystem.
export function candidate(
  group: Group,
  row: Row,
  last: number,
  cutoff: number,
) {
  const b = group.branches.find((branch) => branch.name === row.branch);
  return Boolean(
    row.id &&
    !row.main &&
    !row.locked &&
    row.state === "Ready" &&
    row.files?.length === 0 &&
    last > 0 &&
    last < cutoff &&
    b &&
    b.base?.[0] === 0 &&
    b.tracking?.[0] === 0 &&
    group.base !== "refs/heads/" + b.name,
  );
}
export function unmerged(code: string) {
  return ["DD", "AU", "UD", "UA", "DU", "AA", "UU"].includes(code);
}
export function status(r: Row) {
  if (r.files?.some((f) => unmerged(f.code))) return "Conflict";
  return r.state !== "Ready"
    ? r.state
    : r.locked
      ? "Locked"
      : !r.files
        ? "Unknown"
        : r.files.length
          ? "Modified"
          : r.branch
            ? "Clean"
            : "Detached";
}
export function overlaps(g: Group, r: Row) {
  const paths = (row: Row) =>
    new Set([
      ...(row.committed ?? []),
      ...(row.files ?? []).flatMap((f) => (f.old ? [f.old, f.file] : [f.file])),
    ]);
  const local = paths(r);
  return g.rows
    .filter((q) => q.id !== r.id && q.files)
    .map((q) => ({
      q,
      files: [...paths(q)].filter((path) => local.has(path)),
    }));
}
