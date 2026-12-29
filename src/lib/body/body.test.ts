import { render } from "svelte/server";
import { expect, test } from "vitest";
import { AREAS, ARTWORK, type Side } from "./artwork";
import BodyMap from "./BodyMap.svelte";
import { MUSCLE_AREAS } from "./muscles";

const MUSCLES =
  "Adductors,Back,Biceps,Calves,Cardio,Chest,Core,Forearms,Glutes,Grip,Hamstrings,Hips,Lats,Legs,Lower Back,Mobility,Posterior Chain,Quads,Rear Delts,Shoulders,Triceps,Upper Back".split(",");

test("every muscle name in the exercise list has a mapping", () => {
  expect(MUSCLES.filter((muscle) => !MUSCLE_AREAS.has(muscle))).toEqual([]);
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
