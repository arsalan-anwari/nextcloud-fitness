import { expect, test } from "vitest";
import { exercises, type Exercise } from "./exercises";
import { Filters, findExercises } from "./filters.svelte";

const exercise = (name: string, primary: string, secondary: string[], rest: Partial<Exercise> = {}) => ({
  id: name,
  name,
  primary_muscle: primary,
  secondary_muscles: secondary,
  equipment: "Bodyweight",
  difficulty: "beginner",
  type: "strength",
  ...rest
});

const list = [
  exercise("Pull-up", "Lats", ["Biceps", "Upper Back"], { difficulty: "advanced" }),
  exercise("Barbell Row", "Back", ["Lats"], { equipment: "Barbell" }),
  exercise("Barbell Curl", "Biceps", ["Grip"], { equipment: "Barbell" }),
  exercise("Child's Pose", "Mobility", ["Back"], { type: "stretching" }),
  exercise("Sled", "Something new", [])
];

function find(filters: Partial<Filters>) {
  const { primary, secondary } = findExercises(list, Object.assign(new Filters(), filters));
  return [primary.map(({ name }) => name), secondary.map(({ name }) => name)];
}

test("without filters every exercise is found once", () => {
  expect(find({})).toEqual([list.map(({ name }) => name), []]);
});

test("a muscle splits primary from secondary and lists no exercise twice", () => {
  expect(find({ area: "Lats" })).toEqual([["Pull-up", "Barbell Row"], ["Child's Pose"]]);
  expect(find({ area: "Biceps" })).toEqual([["Barbell Curl"], ["Pull-up"]]);
});

test.each(["pull up", "pullup", "PULL-UP", " up pull "])("search %j finds Pull-up", (search) => {
  expect(find({ search })).toEqual([["Pull-up"], []]);
});

test("search ignores apostrophes and needs every word", () => {
  expect(find({ search: "childs pose" })[0]).toEqual(["Child's Pose"]);
  expect(find({ search: "barbell pose" })).toEqual([[], []]);
});

test("all filters apply together", () => {
  expect(find({ equipment: "Barbell", area: "Biceps" })).toEqual([["Barbell Curl"], []]);
  expect(find({ difficulty: "advanced" })[0]).toEqual(["Pull-up"]);
  expect(find({ type: "stretching", equipment: "Barbell" })).toEqual([[], []]);
});

test("clear brings every shipped exercise back", () => {
  const filters = Object.assign(new Filters(), { search: "x", area: "Chest", equipment: "x", difficulty: "x", type: "x" });
  filters.clear();
  expect(findExercises(exercises, filters).primary).toEqual(exercises);
});
