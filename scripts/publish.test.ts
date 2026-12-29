import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { expect, test } from "vitest";
import { exerciseProblems, listAssets, planProblems } from "./publish.mjs";

test("a changed plan needs a higher version", () => {
  const published = { id: "a", version: 2, title: "A", schedule: [{ days: [] }] };
  expect(planProblems(published, null)).toEqual([]);
  expect(planProblems(structuredClone(published), published)).toEqual([]);
  expect(planProblems({ ...published, version: 3, title: "B" }, published)).toEqual([]);
  for (const changed of [{ title: "B" }, { version: 1 }, { assets: [] }]) {
    expect(planProblems({ ...published, ...changed }, published)).toEqual(["a changed, raise its version above 2"]);
  }
});

test("a published exercise can't disappear", () => {
  const list = (...ids: string[]) => ({ exercises: ids.map((id) => ({ id })) });
  expect(exerciseProblems(list("c", "b", "a"), list("a", "b"))).toEqual([]);
  expect(exerciseProblems(list("a", "b-2"), list("a", "b"))).toEqual([expect.stringContaining("exercise b ")]);
});

test("lists the size and hash of every asset", () => {
  const folder = mkdtempSync(join(tmpdir(), "assets-"));
  writeFileSync(join(folder, "b.svg"), "abc");
  writeFileSync(join(folder, "a.svg"), "");
  expect(listAssets(folder)).toEqual([
    { path: "assets/a.svg", sha256: "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855", size: 0 },
    { path: "assets/b.svg", sha256: "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad", size: 3 }
  ]);
  rmSync(folder, { recursive: true });
  expect(listAssets(folder)).toEqual([]);
});
