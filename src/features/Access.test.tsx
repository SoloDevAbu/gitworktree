// @vitest-environment jsdom
import { expect, vi, it } from "vitest";
import { render, fireEvent } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import { AccessGate } from "./Access";
vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/event", () => ({ listen: async () => () => {} }));
it("only mounts the workspace during access and rechecks on resume", async () => {
  const api = vi.mocked(invoke);
  api
    .mockResolvedValueOnce({ state: "welcome" })
    .mockResolvedValueOnce({ state: "trial", end: 90000, observed: 1 })
    .mockResolvedValueOnce({ state: "expired" })
    .mockResolvedValueOnce({ state: "lifetime", reference: "abcd" });
  const ui = render(
    <AccessGate>
      <p>Catalog mounted</p>
    </AccessGate>,
  );
  const start = await ui.findByText("Start 7-day trial");
  expect(api.mock.calls).toEqual([
    ["workspace", { request: { op: "access" } }],
  ]);
  expect(ui.queryByText("Catalog mounted")).toBeNull();
  fireEvent.click(start);
  await ui.findByText("Catalog mounted");
  fireEvent.focus(window);
  await ui.findByText(/trial has ended/);
  expect(ui.queryByText("Catalog mounted")).toBeNull();
  fireEvent.change(ui.getByLabelText("License key"), {
    target: { value: "test" },
  });
  fireEvent.click(ui.getByText("Activate offline"));
  await ui.findByText("Catalog mounted");
  ui.unmount();
});
