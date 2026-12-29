import { invoke } from "@tauri-apps/api/core";
import { expect, test, vi } from "vitest";
import { history } from "./history.svelte";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));

test("a slow load does not bring back older measurements", async () => {
  const weight = (value: number) => [{ id: "1", metric: "weight", value, measuredAt: "2026-12-29T08:00:00Z" }];
  const slow = Promise.withResolvers<unknown>();
  vi.mocked(invoke).mockReturnValueOnce(slow.promise).mockResolvedValueOnce(weight(82));
  const loading = history.load();
  await history.load();
  slow.resolve(weight(80));
  await loading;
  expect(history.entries?.weight?.[0].value).toBe(82);
});
