import { invoke } from "@tauri-apps/api/core";
import { expect, test, vi } from "vitest";
import { exercises, updateExercises } from "./exercises";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));

test.each(exercises)("$id has a description, 3 to 6 steps and a mistake", ({ description, steps = [], mistakes = [] }) => {
  expect(description?.trim()).toBeTruthy();
  expect(steps.length).toBeGreaterThanOrEqual(3);
  expect(steps.length).toBeLessThanOrEqual(6);
  expect(mistakes.length).toBeGreaterThan(0);
  expect([...steps, ...mistakes].filter((text) => !text.trim())).toEqual([]);
});

test("takes over new videos and texts, but keeps shipped texts that are not in the list", async () => {
  const before = structuredClone(exercises);
  const [first, second] = before;
  const empty = { youtube_id: null, youtube_channel: null, description: null, steps: null, mistakes: null };
  const saved = { ...empty, id: first.id, youtube_id: "old-video-1", youtube_channel: "Old" };
  vi.mocked(invoke)
    .mockResolvedValueOnce([saved, { ...empty, id: second.id }, { ...empty, id: "unknown" }])
    .mockResolvedValueOnce([{ ...saved, youtube_id: "new-video-1", steps: ["New step"] }]);
  await updateExercises();
  expect(exercises).toEqual([
    { ...first, youtube_id: "new-video-1", youtube_channel: "Old", steps: ["New step"] },
    { ...second, youtube_id: undefined, youtube_channel: undefined },
    ...before.slice(2)
  ]);
});
