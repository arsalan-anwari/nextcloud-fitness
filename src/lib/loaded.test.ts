import { expect, test, vi } from "vitest";
import { Loaded } from "./loaded.svelte";

test("a failed load keeps the value, and an older answer changes nothing", async () => {
  vi.spyOn(console, "error").mockImplementation(() => {});
  const answers = [1, 2, 3].map(() => Promise.withResolvers<string>());
  let next = 0;
  const loaded = new Loaded(() => answers[next++].promise);
  const loads = [loaded.load(), loaded.load(), loaded.load()];
  answers[1].resolve("new");
  await loads[1];
  answers[0].reject("too late");
  await loads[0];
  expect([loaded.value, loaded.failed]).toEqual(["new", false]);
  answers[2].reject("broken");
  await loads[2];
  expect([loaded.value, loaded.failed]).toEqual(["new", true]);
});
