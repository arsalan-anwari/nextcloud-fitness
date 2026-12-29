import { expect, test } from "vitest";
import { DAY, nearest, recentChange, splitAtGaps, ticks, trend } from "./chart";

const at = (day: number, value: number) => ({ time: day * DAY, value });
const daily = (count: number, value: (day: number) => number) =>
  Array.from({ length: count }, (_, day) => at(day, value(day)));

test("the trend follows a steady change and evens out daily swings", () => {
  const swinging = daily(60, (day) => 80 - day * 0.1 + (day % 2 ? 0.8 : -0.8));
  expect(trend(swinging)[30].value).toBeCloseTo(77, 1);
});

test("the trend ignores values from before a gap", () => {
  const [before, after] = trend([at(0, 90), at(60, 80)]);
  expect([before.value, after.value]).toEqual([90, 80]);
});

test("a long gap splits the line and missing days do not", () => {
  const points = [at(0, 80), at(9, 81), at(100, 79), at(130, 78)];
  expect(splitAtGaps(points)).toEqual([points.slice(0, 2), points.slice(2)]);
  expect(splitAtGaps([])).toEqual([]);
});

test("finds the point closest in time", () => {
  const points = [at(0, 80), at(10, 81), at(11, 82)];
  expect(nearest(points, 4 * DAY)).toBe(points[0]);
  expect(nearest(points, 99 * DAY)).toBe(points[2]);
});

test("change over a week, else a month, else nothing", () => {
  expect(recentChange([at(0, 83), at(23, 82.8), at(30, 82.4)], 31 * DAY)).toEqual({
    change: -0.4,
    period: "week"
  });
  expect(recentChange([at(0, 86), at(30, 84)], 31 * DAY)).toEqual({ change: -2, period: "month" });
  expect(recentChange([at(0, 86), at(15, 84)], 16 * DAY)).toBeNull();
  expect(recentChange([at(15, 84)], 16 * DAY)).toBeNull();
  expect(recentChange([], 0)).toBeNull();
});

test("an old last entry is no recent change", () => {
  const points = [at(0, 86), at(23, 85), at(30, 84)];
  expect(recentChange(points, 40 * DAY)?.period).toBe("month");
  expect(recentChange(points, 70 * DAY)).toBeNull();
});

test.each([
  [[81.3, 84.6], [80, 82, 84, 86]],
  [[82.4], [82, 82.5]],
  [[82], [82, 82.5]],
  [[79.9, 80.4], [79.5, 80, 80.5]],
  [[70, 100], [70, 80, 90, 100]]
])("ticks for %j are %j", (values, expected) => {
  expect(ticks(values)).toEqual(expected);
});
