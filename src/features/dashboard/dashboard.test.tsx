// @vitest-environment jsdom
import { afterEach, it, expect, vi } from "vitest";
import {
  cleanup,
  fireEvent,
  render,
  waitFor,
  within,
} from "@testing-library/react";
import { Conflicts, History } from "@/features/git/Inspection";
import { Storage } from "@/features/storage/Storage";
import { Workspace as App } from "@/app/App";
import { StorageUsage } from "@/features/storage/StorageUsage";
import {
  defaults,
  type AppearancePreferences,
} from "@/features/appearance/model";
import { breakdown, generatedBytes, summarize } from "./metrics";
import type { Group, Scan, Inventory } from "@/features/workspaces";
import { invoke } from "@tauri-apps/api/core";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/event", () => ({ listen: async () => () => {} }));
afterEach(() => {
  cleanup();
  vi.resetAllMocks();
});
const group: Group = {
  key: "git",
  name: "東京 app",
  base: "",
  fetched: null,
  branches: [],
  rows: [
    {
      id: "one",
      name: "source",
      path: "path with spaces",
      branch: "main",
      main: true,
      head: "1234",
      last: 30,
      state: "Ready",
      files: [{ file: "one", code: "??" }],
      agent: "Codex",
      locked: false,
      prunable: false,
      prune: null,
      committed: null,
    },
  ],
};
const inventory: Inventory = {
  groups: [group],
  errors: 0,
  days: 14,
  roots: ["test"],
  complete: true,
  issues: [],
  watching: false,
  editors: [],
  git: true,
  activity: [],
};
const scan: Scan = {
  errors: 0,
  shared: 128,
  count: 3,
  trees: {
    one: {
      size: 512,
      name: "repo",
      categories: [{ name: "Source & assets", size: 512 }],
    },
    git: { name: ".git", size: 384 },
  },
};

it("reconciles storage without double counting links or nested builds", () => {
  expect(breakdown(scan, [group]).map((t) => t.size)).toEqual([
    512, 0, 0, 384, 128,
  ]);
  expect(summarize(group, scan)).toMatchObject({
    changes: 1,
    unknown: false,
    size: 896,
  });
  expect(
    summarize(
      {
        ...group,
        rows: group.rows.map((r) => ({ ...r, id: "", files: null })),
      },
      scan,
    ),
  ).toMatchObject({ unknown: true, size: undefined });
  expect(
    generatedBytes({
      name: "dist",
      size: 32,
      children: [{ name: "target", size: 20, children: [] }],
    }),
  ).toBe(32);
});
function setup() {
  let prefs = defaults;
  const ops: string[] = [];
  vi.mocked(invoke).mockImplementation(
    async <T,>(_cmd: string, args: unknown) => {
      const { request: r } = args as {
        request: { op: string; appearance: AppearancePreferences };
      };
      ops.push(r.op);
      if (r.op === "setAppearance") prefs = r.appearance;
      return (
        {
          getAppearance: prefs,
          refresh: inventory,
          index: inventory,
          scan,
        } as Record<string, unknown>
      )[r.op] as T;
    },
  );
  return ops;
}
it("distinguishes zero, partial and unscanned storage", () => {
  const ui = render(<StorageUsage groups={[group]} scan={undefined} />);
  expect(ui.getByText("Unscanned")).toBeTruthy();
  ui.rerender(
    <StorageUsage groups={[group]} scan={{ ...scan, trees: {}, shared: 0 }} />,
  );
  expect(ui.getAllByText("0%")).toHaveLength(5);
  expect(ui.container.querySelector(".donut svg")).toBeNull();
  ui.rerender(<StorageUsage groups={[group]} scan={{ ...scan, errors: 2 }} />);
  expect(ui.getByText(/Partial scan · 2 unreadable/)).toBeTruthy();
  expect(ui.container.querySelectorAll(".donut circle")).toHaveLength(5);
  expect(ui.getByText("50%")).toBeTruthy();
});
it("keeps scanned data, independently changes each artwork slot and restores the saved style after remount", async () => {
  const ops = setup();
  const ui = render(<App />);
  await ui.findAllByText("1.0 KB");
  const nav = within(ui.getByRole("navigation"));
  fireEvent.click(nav.getByText("Settings"));
  ops.length = 0;
  const change = async (label: string, value: string) => {
    fireEvent.change(ui.getByLabelText(label), { target: { value } });
    await waitFor(() =>
      expect(ui.getByRole("group").hasAttribute("disabled")).toBe(false),
    );
  };
  const style = async (name: string) => {
    fireEvent.click(ui.getByText(name));
    await waitFor(() =>
      expect(ui.getByRole("group").hasAttribute("disabled")).toBe(false),
    );
  };
  await change("Font size", "Large");
  for (const name of ["aurora", "cosmos", "canyon"])
    await change("Main artwork", name);
  await style("Japan Pixel");
  for (const name of ["fuji", "torii", "sakura"])
    await change("Main artwork", name);
  await change("Sidebar artwork", "off");
  await style("Midnight Dunes");
  const shell = ui.container.querySelector(".shell")!;
  expect(shell.getAttribute("data-main")).toBe("canyon");
  expect(shell.getAttribute("data-sidebar")).toBe("off");
  await style("Japan Pixel");
  expect(shell.getAttribute("data-main")).toBe("sakura");
  expect(shell.getAttribute("data-sidebar")).toBe("off");
  fireEvent.click(nav.getByText("Projects"));
  expect(ops).toEqual(Array(11).fill("setAppearance"));
  expect(ui.getAllByText("1.0 KB").length).toBeGreaterThan(0);
  fireEvent.click(ui.getByRole("button", { name: "Expand 東京 app" }));
  fireEvent.click(ui.getByText("source"));
  expect(ui.getByText("Parallel changes")).toBeTruthy();
  fireEvent.click(nav.getByText("Settings"));
  await style("Midnight Dunes");
  await style("Japan Pixel");
  fireEvent.click(nav.getByText("Projects"));
  expect(ui.getByText("1.0 KB")).toBeTruthy();
  ui.unmount();
  const restart = render(<App />);
  await restart.findAllByText("1.0 KB");
  expect(
    restart.container.querySelector(".shell")?.getAttribute("data-font"),
  ).toBe("Large");
  expect(
    restart.container.querySelector(".shell")?.getAttribute("data-sidebar"),
  ).toBe("off");
});
it("rolls back an unsuccessful appearance write without refreshing", async () => {
  const ops = setup();
  const ui = render(<App />);
  await ui.findAllByText("1.0 KB");
  fireEvent.click(ui.getByText("Settings"));
  vi.mocked(invoke).mockRejectedValueOnce(new Error("disk full"));
  fireEvent.click(ui.getByText("Japan Pixel"));
  await ui.findByRole("alert");
  expect(ui.container.querySelector(".shell")?.getAttribute("data-theme")).toBe(
    "midnight-dunes",
  );
  expect(ops).toEqual(["getAppearance", "refresh", "index", "scan"]);
});
it("keeps agent, repository and review navigation connected to inventory", async () => {
  setup();
  const ui = render(<App />);
  await ui.findAllByText("1.0 KB");
  const home = within(ui.getByRole("navigation")).getByText("Overview");
  expect(home.closest("button")?.getAttribute("aria-current")).toBe("page");
  for (const [text, field, value] of [
    ["Review Candidates", "Filter", "Review candidates"],
    ["With Changes", "Filter", "Modified"],
    ["Codex", "Agent", "Codex"],
  ] as const) {
    fireEvent.click(ui.getByText(text));
    expect((ui.getByLabelText(field) as HTMLSelectElement).value).toBe(value);
    fireEvent.click(home);
  }
  fireEvent.click(ui.getByText("東京 app"));
  expect((ui.getByLabelText("Repository") as HTMLSelectElement).value).toBe(
    "git",
  );
  fireEvent.click(within(ui.getByRole("navigation")).getByText("Projects"));
  fireEvent.click(within(ui.getByRole("navigation")).getByText("Storage"));
  fireEvent.click(ui.getByText("Cleanup"));
  fireEvent.change(ui.getByLabelText("Filter"), {
    target: { value: "Prunable" },
  });
  expect((ui.getByLabelText("Filter") as HTMLSelectElement).value).toBe(
    "Prunable",
  );
  expect(ui.getByText("No matching worktrees.")).toBeTruthy();
});
it("supports a first launch without roots or Git and an artwork reset", async () => {
  setup();
  vi.mocked(invoke)
    .mockResolvedValueOnce(defaults)
    .mockResolvedValueOnce({ ...inventory, groups: [], roots: [], git: false });
  const ui = render(<App />);
  await ui.findByText(/Install Git/);
  expect(ui.getByText(/Find your Git projects/)).toBeTruthy();
  expect(ui.queryByText("Scan storage")).toBeNull();
  fireEvent.click(ui.getByText("Settings"));
  fireEvent.change(ui.getByLabelText("Sidebar artwork"), {
    target: { value: "dunes" },
  });
  await waitFor(() =>
    expect(ui.getByRole("group").hasAttribute("disabled")).toBe(false),
  );
  fireEvent.click(ui.getByText("Restore theme defaults"));
  await waitFor(() =>
    expect(
      ui.container.querySelector(".shell")?.getAttribute("data-sidebar"),
    ).toBe("off"),
  );
});

it("requires review before starting discovery and automatically measures validated projects", async () => {
  const ops = setup();
  vi.mocked(invoke)
    .mockResolvedValueOnce(defaults)
    .mockResolvedValueOnce({ ...inventory, groups: [], roots: [] });
  const ui = render(<App />);
  await ui.findByText("Find your Git projects");
  expect(ops).toEqual([]);
  vi.mocked(invoke).mockResolvedValueOnce({
    ticket: "folder-ticket",
    roots: ["Trusted projects"],
    denied: 0,
  });
  fireEvent.click(ui.getByLabelText(/Entire computer/));
  fireEvent.click(ui.getByText("Review locations"));
  await ui.findByText("Trusted projects");
  expect(ops).toEqual([]);
  fireEvent.click(ui.getByText("Allow and scan"));
  await ui.findAllByText("1.0 KB");
  expect(ops).toEqual(["accept", "refresh", "index", "scan"]);
});

it("distinguishes unmerged files from path overlap and predictions", () => {
  const row = group.rows[0]!;
  const other = {
    ...row,
    id: "two",
    name: "second",
    path: "two",
    files: [{ file: "one", code: "UU" }],
  };
  const open = vi.fn();
  const ui = render(
    <Conflicts
      groups={[
        {
          ...group,
          rows: [row, other],
          predictions: [
            {
              left: "a",
              right: "b",
              files: ["different"],
              state: "conflict",
              a: "source",
              b: "second",
            },
          ],
        },
      ]}
      onOpen={open}
    />,
  );
  expect(ui.getByText(/Overlapping paths/)).toBeTruthy();
  expect(ui.getByText(/Predicted conflict/)).toBeTruthy();
  fireEvent.click(ui.getByText("Unresolved · second"));
  expect(open).toHaveBeenCalledWith(
    expect.objectContaining({ key: "git" }),
    other,
  );
});
it("loads history with authors, both merge parents and HEAD labels", async () => {
  // jsdom has no layout engine. Check that selecting a commit reveals its inspector.
  const scroll = vi.fn();
  Object.defineProperty(HTMLElement.prototype, "scrollIntoView", {
    value: scroll,
    configurable: true,
  });
  const commit = {
    id: "1234",
    title: "Merge payment",
    parents: ["5678", "9999"],
    author: "Taylor",
    refs: "main",
    time: "20",
  };
  vi.mocked(invoke).mockResolvedValueOnce([commit]);
  const ui = render(<History id="one" group={group} />);
  await ui.findByText("Merge payment");
  expect(ui.getByText(/Taylor/)).toBeTruthy();
  expect(ui.getByText(/◆ source/)).toBeTruthy();
  expect(ui.container.querySelectorAll(".graph line")).toHaveLength(2);
  vi.mocked(invoke).mockResolvedValueOnce({
    left: {
      oid: "1234",
      author: "Taylor",
      message: "Merge payment",
      parents: "5678 9999",
      time: "20",
      committed: "20",
      committer: "Taylor",
    },
    stats: "1 0 source.ts",
    patch: "diff --git a/source.ts b/source.ts\n+added",
  });
  fireEvent.click(ui.getByText("Merge payment"));
  expect(scroll).toHaveBeenCalledWith({ block: "start" });
  Reflect.deleteProperty(HTMLElement.prototype, "scrollIntoView");
  expect(await ui.findByText(/Parents · 5678 9999/)).toBeTruthy();
  expect(ui.getByText(/diff --git/)).toBeTruthy();
});
it("drills into a category and requests a scoped folder preview without deleting", async () => {
  const measured = {
    ...scan,
    trees: {
      one: {
        name: "app",
        size: 128,
        categories: [
          {
            name: "Build outputs",
            size: 128,
            children: [{ name: "dist", size: 128, target: "opaque" }],
          },
        ],
      },
    },
  };
  const ui = render(
    <Storage
      groups={[group]}
      initialTree="one"
      scope="git"
      scan={measured}
      busy={false}
      rescan={vi.fn()}
      refresh={vi.fn()}
    />,
  );
  for (const name of [/Build outputs/, /東京 app/, /source · main/, /dist/]) {
    fireEvent.click(ui.getByRole("button", { name }));
  }
  vi.mocked(invoke).mockResolvedValueOnce({
    token: "review",
    item: { path: "app/dist", bytes: 128, count: 1 },
  });
  fireEvent.click(ui.getByText("Review folder cleanup"));
  await ui.findByText("Move to system trash");
  expect(invoke).toHaveBeenCalledWith("workspace", {
    request: { op: "trashPreview", target: "opaque" },
  });
  fireEvent.click(ui.getByText("Cancel"));
  expect(invoke).toHaveBeenCalledTimes(1);
});
