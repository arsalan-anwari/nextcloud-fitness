import { render } from "svelte/server";
import { expect, test } from "vitest";
import { exercises } from "../lib/exercises/exercises";
import ExerciseDetail from "./ExerciseDetail.svelte";

const show = (id: string) => render(ExerciseDetail, { props: { id } }).body;

test("an unknown exercise shows a message", () => {
  expect(show("made-up-by-a-plan")).toContain("no details for this exercise");
});

test("description, steps and mistakes only show when present", () => {
  const plain = { ...exercises[0], description: undefined, steps: undefined, mistakes: undefined };
  exercises.push(
    { ...plain, id: "plain" },
    { ...plain, id: "empty", steps: [], mistakes: [] },
    { ...plain, id: "full", description: "About it", steps: ["Do it"], mistakes: ["Rushing"] }
  );
  for (const id of ["plain", "empty"]) expect(show(id)).not.toMatch(/<h2|<ol|<ul/);
  expect(show("full")).toMatch(/About it[^]*Steps[^]*Do it[^]*Common mistakes[^]*Rushing/);
});

test("an exercise from a plan shows its steps without a drawing", () => {
  const planExercise = {
    id: "my-row",
    name: "My row",
    primary_muscle: "Back",
    equipment: "Towel",
    steps: ["Pull"],
    frames: [],
    attribution: "Me"
  };
  const { body } = render(ExerciseDetail, { props: { id: "my-row", planExercise } });
  expect(body).toMatch(/My row[^]*Towel[^]*Pull/);
  expect(body).not.toMatch(/exercise-drawings|Difficulty/);
});
