import { expect, test, vi } from "vitest";
import { formatAgo, toDateTimeInput, toRfc3339 } from "./datetime";

test("writes local time that Date reads back", () => {
  expect(toDateTimeInput(new Date(2026, 11, 29, 8, 5))).toBe("2026-12-29T08:05");
  expect(new Date("2026-12-29T08:05")).toEqual(new Date(2026, 11, 29, 8, 5));
});

test("writes the local time with its UTC offset", () => {
  const date = new Date(2026, 11, 29, 8, 5, 30);
  expect(new Date(toRfc3339(date))).toEqual(date);
  const zone = vi.spyOn(date, "getTimezoneOffset");
  zone.mockReturnValue(-330);
  expect(toRfc3339(date)).toMatch(/:30\+05:30$/);
  zone.mockReturnValue(210);
  expect(toRfc3339(date)).toMatch(/:30-03:30$/);
});

const nine = new Date(2026, 11, 29, 9, 0).getTime();

test.each([
  [new Date(2026, 11, 29, 9, 5), "just now"],
  [new Date(2026, 11, 29, 8, 59, 1), "just now"],
  [new Date(2026, 11, 29, 8, 59), "1 minute ago"],
  [new Date(2026, 11, 29, 8, 55), "5 minutes ago"],
  [new Date(2026, 11, 28, 23, 0), "10 hours ago"],
  [new Date(2026, 11, 28, 8, 0), "yesterday"],
  [new Date(2026, 11, 27, 23, 0), "2 days ago"],
  [new Date(2026, 5, 1, 9, 0), "211 days ago"]
])("%s is %s", (time, text) => {
  expect(formatAgo(time.getTime(), nine)).toBe(text);
});
