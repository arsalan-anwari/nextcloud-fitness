import { expect, test } from "vitest";
import { entriesToSave } from "./measurements";

const weight = (value: number) => ({ metric: "weight", value });
const waist = { metric: "waist", value: 84 };

test("an unchanged weight counts when it is the only value", () => {
  expect(entriesToSave({}, 82.4, null)).toEqual([weight(82.4)]);
  expect(entriesToSave({}, 82.4, false)).toEqual([]);
  expect(entriesToSave({}, undefined, null)).toEqual([]);
});

test("the last weight is not saved again next to a new waist, unless the user says so", () => {
  expect(entriesToSave({ waist: 84 }, 82.4, null)).toEqual([waist]);
  expect(entriesToSave({ waist: 84 }, 82.4, true)).toEqual([weight(82.4), waist]);
});

test("a typed weight is saved with the rest until the user leaves it out", () => {
  expect(entriesToSave({ weight: 82, waist: 84 }, 82.4, null)).toEqual([weight(82), waist]);
  expect(entriesToSave({ weight: 82, waist: 84 }, 82.4, false)).toEqual([waist]);
});

test("a cleared field saves nothing", () => {
  expect(entriesToSave({ weight: null, waist: null }, 82.4, null)).toEqual([]);
});
