import { render } from "svelte/server";
import { expect, test } from "vitest";
import { DIFFICULTIES, exercises, TYPES } from "../exercises/exercises";
import { AREAS, ARTWORK, type Side } from "./artwork";
import BodyMap from "./BodyMap.svelte";
import { MUSCLE_AREAS } from "./muscles";

const MUSCLES = exercises.flatMap((exercise) => [exercise.primary_muscle, ...exercise.secondary_muscles]);

test("every muscle name in the exercise list has a mapping", () => {
  expect(MUSCLES.filter((muscle) => !MUSCLE_AREAS.has(muscle))).toEqual([]);
});

test("every exercise has a valid difficulty and type", () => {
  const invalid = exercises.filter(
    ({ difficulty, type }) => !DIFFICULTIES.includes(difficulty) || !TYPES.includes(type)
  );
  expect(invalid).toEqual([]);
});

test("only mobility and cardio light up nothing", () => {
  const empty = [...MUSCLE_AREAS].filter(([, areas]) => areas.length === 0);
  expect(empty.map(([muscle]) => muscle)).toEqual(["Cardio", "Mobility"]);
});

test("every area is drawn and can be tapped", () => {
  const labels = (side: Side) => {
    const { body } = render(BodyMap, { props: { side, selected: [], onselect: () => {} } });
    return [...body.matchAll(/role="button"[^>]*aria-label="([^"]+)"/g)].map((match) => match[1]);
  };
  expect(labels("front")).toEqual(AREAS.filter((area) => ARTWORK.front.muscles[area]));
  expect(new Set([...labels("front"), ...labels("back")])).toEqual(new Set(AREAS));
});
