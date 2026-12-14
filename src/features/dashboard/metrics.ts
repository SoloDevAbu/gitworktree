import type { Group, Row, Scan, Tree } from "@/features/workspaces";

export function latest(group: Group, row: Row) {
  return Math.max(
    row.last,
    Number(group.branches.find((b) => b.name === row.branch)?.time) || 0,
  );
}
export function summarize(group: Group, scan: Scan | undefined) {
  let changes = 0,
    unknown = false,
    time = 0;
  let size = scan?.trees[group.key]?.size;
  for (const row of group.rows) {
    if (row.state === "Bare") continue;
    changes += row.files?.length ?? 0;
    if (!row.files || row.state !== "Ready") unknown = true;
    time = Math.max(time, latest(group, row));
    const n = scan?.trees[row.id]?.size;
    size = size === undefined || n === undefined ? undefined : size + n;
  }
  if (group.cached && group.measured != null) size = group.measured;
  return { group, time, size, changes, unknown };
}
export function breakdown(scan: Scan, groups: Group[]) {
  const metadata = new Set(groups.map((g) => g.key));
  const labels = [
    "Source & assets",
    "Dependencies",
    "Build outputs",
    "Git data",
    "Other",
  ];
  const sizes = [0, 0, 0, 0, scan.shared];
  for (const [key, tree] of Object.entries(scan.trees)) {
    if (metadata.has(key)) {
      sizes[3]! += tree.size;
      continue;
    }
    let remaining = tree.size;
    for (const part of tree.categories ?? []) {
      const i = labels.indexOf(part.name);
      if (i >= 0 && i < 3) {
        sizes[i]! += part.size;
        remaining -= part.size;
      }
    }
    sizes[4]! += remaining;
  }
  return labels.map((label, i) => ({ label, size: sizes[i]! }));
}
export function generatedBytes(tree: Tree | undefined): number {
  if (!tree) return 0;
  if (tree.categories)
    return tree.categories.reduce(
      (total, t) =>
        total +
        (["Dependencies", "Build outputs", "Caches"].includes(t.name)
          ? t.size
          : 0),
      0,
    );
  if (
    tree.children &&
    /^(node_modules|dist|target|\.next|\.cache)$/.test(tree.name)
  )
    return tree.size;
  return tree.children?.reduce((sum, t) => sum + generatedBytes(t), 0) ?? 0;
}
export function ago(time: number, now: number) {
  if (!time) return "Unknown";
  const min = Math.floor((now - time) / 60);
  return min < 1
    ? "Just now"
    : min < 60
      ? min + " min ago"
      : min < 1440
        ? Math.floor(min / 60) + " hr ago"
        : min < 43200
          ? Math.floor(min / 1440) + " d ago"
          : new Date(time * 1000).toLocaleDateString();
}
