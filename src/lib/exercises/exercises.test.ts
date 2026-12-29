import { expect, test } from "vitest";
import { exercises } from "./exercises";

test.each(exercises)("$id has a description, 3 to 6 steps and a mistake", ({ description, steps = [], mistakes = [] }) => {
  expect(description?.trim()).toBeTruthy();
  expect(steps.length).toBeGreaterThanOrEqual(3);
  expect(steps.length).toBeLessThanOrEqual(6);
  expect(mistakes.length).toBeGreaterThan(0);
  expect([...steps, ...mistakes].filter((text) => !text.trim())).toEqual([]);
});
