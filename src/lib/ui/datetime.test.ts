import { expect, test, vi } from "vitest";
import { toDateTimeInput, toRfc3339 } from "./datetime";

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
