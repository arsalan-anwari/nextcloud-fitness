import { expect, test } from "vitest";
import { exercises } from "./exercises.json";

const drawings = import.meta.glob<string>("/public/exercise-drawings/**/*.svg", {
  query: "?raw",
  import: "default",
  eager: true
});

const PLAIN_PATH =
  /^<svg xmlns="http:\/\/www\.w3\.org\/2000\/svg" width="512" height="512" viewBox="0 0 512 512"><path fill="#fff" fill-rule="evenodd" d="[\d\s.,a-z-]+"\/><\/svg>$/i;

test.each(exercises.map(({ id }) => id))("%s has a start and end pose", (id) => {
  for (const pose of ["start", "end"]) {
    expect(drawings).toHaveProperty([`/public/exercise-drawings/${id}/${pose}.svg`]);
  }
});

test("drawings hold one plain path and nothing that can run or load", () => {
  const unsafe = Object.keys(drawings).filter((file) => !PLAIN_PATH.test(drawings[file]));
  expect(unsafe).toEqual([]);
});
