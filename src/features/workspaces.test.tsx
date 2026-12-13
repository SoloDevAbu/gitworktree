// @vitest-environment jsdom
import { it, expect } from "vitest";
import { render, fireEvent } from "@testing-library/react";
import { categories } from "./storage/Storage";
import { Treemap, regions } from "./Visuals";
import {
  relation,
  bytes,
  candidate,
  overlaps,
  type Branch,
  type Row,
  type Group,
} from "./workspaces";
const row: Row = {
  id: "a",
  name: "checkout",
  path: "checkout",
  branch: "topic",
  head: "a",
  main: false,
  locked: false,
  state: "Ready",
  files: [],
  last: 10,
  prunable: false,
  prune: null,
  agent: null,
  committed: ["src/lib.rs"],
};
const group: Group = {
  name: "repo",
  key: "repo",
  rows: [row],
  base: "refs/heads/main",
  fetched: null,
  branches: [
    {
      name: "topic",
      time: "10",
      up: "refs/remotes/origin/topic",
      oid: "a",
      base: [0, 2],
      tracking: [0, 0],
    },
  ],
};
it("suggests review only for inactive, clean, merged, tracked worktrees", () => {
  expect(candidate(group, row, 10, 20)).toBe(true);
  for (const changed of [
    { main: true },
    { locked: true },
    { files: null },
    { files: [{ file: "secret", code: "??" }] },
  ])
    expect(candidate(group, { ...row, ...changed }, 10, 20)).toBe(false);
  expect(candidate(group, row, 30, 20)).toBe(false);
  expect(
    candidate(
      {
        ...group,
        branches: group.branches.map((b) => ({ ...b, tracking: null })),
      },
      row,
      10,
      20,
    ),
  ).toBe(false);
});
it("matches committed paths with a rename in another worktree", () => {
  const other = {
    ...row,
    id: "b",
    committed: [],
    files: [{ old: "src/lib.rs", file: "src/app.rs", code: "R " }],
  };
  expect(overlaps({ ...group, rows: [row, other] }, row)[0]?.files).toEqual([
    "src/lib.rs",
  ]);
});
it("keeps unknown tracking separate from confirmed merge", () => {
  const b: Branch = {
    base: null,
    tracking: null,
    name: "topic",
    oid: "",
    time: "",
    up: "",
  };
  expect(relation(b)).toBe("Unknown");
  expect(relation({ ...b, base: [0, 1] })).toBe("Merged");
  expect(relation({ ...b, base: [2, 1] })).toBe("Diverged");
  expect(relation({ ...b, base: [1, 0] })).toBe("Unmerged");
});
it("drills down from storage totals and back", () => {
  const ui = render(
    <Treemap
      root={{
        name: "Repo",
        size: 1024,
        children: [
          {
            name: "target",
            size: 1024,
            children: [{ name: "bundle", size: 1024 }],
          },
        ],
      }}
    />,
  );
  expect(bytes(1024)).toBe("1.0 KB");
  fireEvent.click(ui.getByRole("button", { name: /target/ }));
  expect(ui.getByRole("button", { name: /bundle/ })).toBeTruthy();
  fireEvent.click(ui.getByRole("button", { name: /Repo/ }));
  expect(ui.queryByRole("button", { name: /bundle/ })).toBeNull();
});

it("sizes each rectangle by measured bytes, excludes duplicates and scopes Git data", () => {
  const scan = {
    count: 4,
    shared: 25,
    errors: 0,
    trees: {
      repo: { name: ".git", size: 50 },
      a: {
        name: "checkout",
        size: 125,
        categories: [
          { name: "Dependencies", size: 100 },
          { name: "Source & assets", size: 25 },
        ],
      },
    },
  };
  const global = categories([group], scan, "", "");
  expect(global.size).toBe(200);
  expect(categories([group], scan, "repo", "").size).toBe(175);
  expect(categories([group], scan, "repo", "a").size).toBe(125);
  for (const { w, h, t } of regions(global.children!))
    expect((w * h) / (800 * 320)).toBeCloseTo(t.size / global.size);
});
