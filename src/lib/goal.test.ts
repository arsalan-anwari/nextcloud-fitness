import { expect, test } from "vitest";
import { DAY } from "./chart";
import { goalText, judge, reachTime, startTarget, targetLimits, verdictText, type Goal } from "./goal";

const NOW = new Date(2026, 11, 29, 12).getTime();
const at = (daysAgo: number, value: number) => ({ time: NOW - daysAgo * DAY, value });
const swing = (day: number) => [0.6, -0.4, 0.1, -0.7, 0.5, -0.2, 0.1][day % 7];

/** Oldest first, ends at `end` kg today */
const weights = (perWeek: number, end = 82, days = Array.from({ length: 29 }, (_, i) => 28 - i)) =>
  days.map((day) => at(day, end - (perWeek * day) / 7 + swing(day)));

const goal = (kind: Goal["kind"], targetKg: number, weeklyRateKg: number | null, daysAgo = 60): Goal => ({
  kind,
  targetKg,
  weeklyRateKg,
  startedAt: new Date(NOW - daysAgo * DAY).toISOString()
});
const cut = goal("cut", 78, 0.5);
const gain = goal("gain", 88, 0.25);
const maintain = goal("maintain", 82, null);
const verdict = (goal: Goal, points: ReturnType<typeof weights>, now = NOW) => judge(goal, points, now).verdict;

test.each([
  [-0.5, "on-track"],
  [-0.3, "on-track"],
  [-0.7, "on-track"],
  [-1, "too-fast"],
  [-0.1, "too-slow"],
  [0, "too-slow"],
  [0.3, "wrong-way"]
])("a cut of 0.5 kg a week with %d kg a week is %s", (perWeek, expected) => {
  const result = judge(cut, weights(perWeek), NOW);
  expect(result.verdict).toBe(expected);
  expect(result.change).toBeCloseTo(perWeek, 1);
});

test.each([
  [0.25, "on-track"],
  [0.6, "too-fast"],
  [0, "too-slow"],
  [-0.3, "wrong-way"]
])("a gain of 0.25 kg a week with %d kg a week is %s", (perWeek, expected) => {
  expect(verdict(gain, weights(perWeek))).toBe(expected);
});

test("maintain is a range of 2% around the target", () => {
  expect(verdict(maintain, weights(0))).toBe("on-track");
  expect(verdict(maintain, weights(0, 83.3))).toBe("on-track");
  expect(verdict(maintain, weights(0, 84.5))).toBe("above");
  expect(verdict(maintain, weights(0, 79.5))).toBe("below");
});

test("too few days, too short or nothing recent is not enough data", () => {
  expect(verdict(cut, [])).toBe("not-enough");
  expect(verdict(cut, weights(-0.5, 82, [28, 14, 0]))).toBe("not-enough");
  expect(verdict(cut, weights(-0.5, 82, [28, 14, 0, 0, 0]))).toBe("not-enough");
  expect(verdict(cut, weights(-0.5, 82, [19, 15, 10, 5, 0]))).toBe("not-enough");
  expect(verdict(cut, weights(-0.5), NOW + 10 * DAY)).toBe("on-track");
  expect(verdict(cut, weights(-0.5), NOW + 11 * DAY)).toBe("not-enough");
  expect(judge(maintain, weights(0, 82, [3, 2, 1, 0]), NOW)).toEqual({ verdict: "not-enough", change: null });
});

test("weighing once a week is enough", () => {
  expect(verdict(cut, weights(-0.5, 82, [21, 14, 7, 0]))).toBe("on-track");
});

test("weights from before a gap or before the start of the goal do not count", () => {
  const old = weights(0, 95, [90, 80, 70, 60, 50]);
  expect(verdict(cut, [...old, ...weights(-0.5, 82, [3, 2, 1, 0])])).toBe("not-enough");
  expect(judge(cut, [...old, ...weights(-0.5)], NOW).change).toBeCloseTo(-0.5, 1);
  expect(verdict(goal("cut", 78, 0.5, 5), weights(0.5))).toBe("not-enough");
});

test("a gap within the period is fine", () => {
  expect(verdict(cut, weights(-0.5, 82, [28, 27, 26, 25, 3, 2, 1, 0]))).toBe("on-track");
});

test("weights from the day the goal starts count, also from earlier that day", () => {
  const points = weights(-0.5, 82, [21, 14, 7, 0]);
  const startedAt = new Date(points[0].time + 3 * 3_600_000).toISOString();
  expect(verdict({ ...cut, startedAt }, points)).toBe("on-track");
});

test("the target is reached when the trend passes it, not a single low day", () => {
  expect(verdict(cut, weights(-0.5, 77.5))).toBe("reached");
  expect(verdict(gain, weights(0.25, 88.5))).toBe("reached");
  expect(verdict(cut, [...weights(-0.5, 80), at(0, 77.9)])).toBe("on-track");
});

test("a reached target stays reached while the weight stays close to it", () => {
  const after = (end: number) => [
    ...weights(-0.5, 77.5).map(({ time, value }) => ({ time: time - 29 * DAY, value })),
    ...weights(0, end)
  ];
  expect(verdict(cut, after(78.4))).toBe("reached");
  expect(verdict(cut, after(81))).toBe("too-slow");
});

test("a start already below the target is not a reached cut", () => {
  expect(verdict(goal("cut", 81, 0.5), weights(0.5, 82, [28, 21, 14, 7, 0]))).toBe("wrong-way");
});

test.each([82.4, 85, 50.1])("starting values at %d kg are within the limits", (weight) => {
  for (const kind of ["cut", "gain", "maintain"] as const) {
    const { min, max } = targetLimits(kind, weight);
    expect(startTarget(kind, weight)).toBeGreaterThanOrEqual(min);
    expect(startTarget(kind, weight)).toBeLessThanOrEqual(max);
  }
  expect(targetLimits("cut", weight).max).toBeLessThan(weight);
  expect(targetLimits("gain", weight).min).toBeGreaterThan(weight);
});

test("the date follows from the distance and the weekly rate", () => {
  expect(reachTime(cut, [at(0, 80)], NOW)).toBe(NOW + 28 * DAY);
  expect(reachTime(cut, [at(0, 77)], NOW)).toBeNull();
  expect(reachTime(maintain, [at(0, 80)], NOW)).toBeNull();
});

test("texts name the goal and the direction", () => {
  expect(goalText(cut)).toBe("Goal: cut to 78 kg");
  expect(goalText(maintain)).toBe("Goal: maintain 82 kg");
  expect(goalText(null)).toBe("Set a goal");
  expect(verdictText(cut, "wrong-way", [], NOW).title).toBe("Your weight is going up, not down");
  expect(verdictText(gain, "wrong-way", [], NOW).title).toBe("Your weight is going down, not up");
});
