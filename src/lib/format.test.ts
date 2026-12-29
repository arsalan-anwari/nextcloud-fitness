import { expect, test } from "vitest";
import { formatAgo } from "./format";

const now = new Date(2026, 11, 29, 9, 0).getTime();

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
  expect(formatAgo(time.getTime(), now)).toBe(text);
});
