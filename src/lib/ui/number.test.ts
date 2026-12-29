import { expect, test } from "vitest";
import { readNumber, stepNumber } from "./number";

const weight = { min: 20, max: 400, decimals: 1 };

test.each([
  ["82,4", 82.4],
  ["82.4", 82.4],
  [" 82, ", 82],
  ["82,46", 82.5],
  ["20", 20]
])("reads %j as %d", (text, value) => {
  expect(readNumber(text, weight)).toEqual({ value, error: "" });
});

test("an empty field is not an error", () => {
  expect(readNumber(" ", weight)).toEqual({ value: null, error: "" });
});

test.each(["abc", "1,234.5", "-82", "8e1", ",", "19,9", "401"])("rejects %j", (text) => {
  expect(readNumber(text, weight)).toEqual({ value: null, error: "Enter a number from 20 to 400" });
});

test("steps without rounding noise and stays inside the limits", () => {
  expect(stepNumber(82.2, 0.1, weight)).toBe(82.3);
  expect(stepNumber(400, 0.1, weight)).toBe(400);
  expect(stepNumber(20, -0.1, weight)).toBe(20);
  expect(stepNumber(null, 0.1, weight)).toBe(20.1);
});
