import { expect, test } from "vitest";
import { toDateTimeInput } from "./datetime";

test("writes local time that Date reads back", () => {
  expect(toDateTimeInput(new Date(2026, 11, 29, 8, 5))).toBe("2026-12-29T08:05");
  expect(new Date("2026-12-29T08:05")).toEqual(new Date(2026, 11, 29, 8, 5));
});
