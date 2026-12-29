import { beforeEach, expect, test, vi } from "vitest";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));

import { invoke } from "@tauri-apps/api/core";
import { currentSync } from "../currentSync.svelte";
import type { LibraryPlan } from "./catalog";
import { addPlan, hasUpdate, libraryProblem, loadDrawing, openPreview, planFacts } from "./library";

const plan: LibraryPlan = {
  id: "upper-body",
  version: 2,
  title: "Upper body",
  summary: "Two workouts",
  level: "intermediate",
  weeks: 4,
  days_per_week: 1,
  installed: null
};
const installed = (version: number) => ({ ...plan, installed: { version, edited: false, following: false } });
const answer = vi.mocked(invoke);
const commands = () => answer.mock.calls.map(([command]) => command);

beforeEach(() => vi.resetAllMocks());

test("only an older installed plan has an update", () => {
  expect([plan, installed(1), installed(2), installed(3)].map(hasUpdate)).toEqual([false, true, false, false]);
});

test("describes a plan and every error", () => {
  expect(planFacts(plan)).toBe("Medium, 4 weeks, 1 day a week");
  expect(libraryProblem("offline")).toBe("Offline");
  expect(libraryProblem(new Error("other"))).toBe("Something went wrong. Try again");
});

test("an invalid plan is asked once more after refreshing the list", async () => {
  answer.mockRejectedValueOnce("invalid").mockResolvedValueOnce({ plans: [], error: null }).mockResolvedValueOnce(plan);
  expect(await openPreview("upper-body")).toBe(plan);
  expect(commands()).toEqual(["preview_plan", "get_library", "preview_plan"]);
  expect(answer).toHaveBeenCalledWith("get_library", { refresh: true });
});

test("other errors are not tried again, and only an added plan reloads the screens", async () => {
  const soon = vi.spyOn(currentSync, "soon").mockImplementation(() => {});
  const version = currentSync.workoutsVersion;
  answer.mockRejectedValueOnce("offline");
  await expect(addPlan("upper-body")).rejects.toBe("offline");
  expect([commands(), currentSync.workoutsVersion, soon.mock.calls.length]).toEqual([["install_plan"], version, 0]);
  await addPlan("upper-body");
  expect([currentSync.workoutsVersion, soon.mock.calls.length]).toEqual([version + 1, 1]);
});

test("missing drawings are downloaded once for all exercises, and offline is no error", async () => {
  let online = false;
  let stored: string[] = [];
  answer.mockImplementation(async (command) => {
    if (command === "get_drawing") return stored;
    if (!online) throw "offline";
    stored = ["data:image/svg+xml;base64,"];
    return true;
  });
  expect(await Promise.all([loadDrawing("a", "x"), loadDrawing("a", "y")])).toEqual([[], []]);
  expect(commands().filter((command) => command === "fetch_drawings")).toHaveLength(1);
  online = true;
  expect(await loadDrawing("a", "x")).toHaveLength(1);
  answer.mockClear();
  await loadDrawing("a", "x");
  expect(commands()).toEqual(["get_drawing"]);
});
