import { expect, test } from "vitest";
import { chooseLicence, groupLicences, shippedCrates } from "./licenses.mjs";

test("chooses Apache-2.0 only when it is enough on its own", () => {
  expect(["MIT OR Apache-2.0", "Apache-2.0/MIT", "Apache-2.0"].map(chooseLicence)).toEqual(Array(3).fill("Apache-2.0"));
  expect(chooseLicence("(MIT OR Apache-2.0) AND Unicode-3.0")).toBe("(MIT OR Apache-2.0) AND Unicode-3.0");
  expect(chooseLicence("Unlicense/MIT")).toBe("Unlicense OR MIT");
});

test("leaves out the app itself, macros, and crates used only to build or test", () => {
  const crate = (id: string, kind = "lib") => ({ id, source: id === "app" ? null : "registry", targets: [{ kind: [kind] }] });
  const needs = (pkg: string, ...kinds: (string | null)[]) => ({ pkg, dep_kinds: kinds.map((kind) => ({ kind })) });
  const packages = [crate("app"), crate("used"), crate("deep"), crate("build"), crate("macro", "proc-macro"), crate("by-macro")];
  const nodes = [
    { id: "app", deps: [needs("used", "build", null), needs("build", "build", "dev"), needs("macro", null)] },
    { id: "used", deps: [needs("deep", null)] },
    { id: "deep", deps: [needs("used", null)] },
    { id: "build", deps: [] },
    { id: "macro", deps: [needs("by-macro", null)] },
    { id: "by-macro", deps: [] }
  ];
  const found = shippedCrates({ packages, resolve: { root: "app", nodes } });
  expect(found.map(({ id }: { id: string }) => id)).toEqual(["used", "deep"]);
});

test("libraries share an entry only when licence and text are the same", () => {
  const library = (name: string, licence: string, text: string) => ({ name, licence, text });
  expect(
    groupLicences([library("z", "ISC", "Z"), library("b", "MIT", "Ann"), library("a", "MIT", "Ann"), library("c", "MIT", "Bob")])
  ).toEqual([
    { licence: "MIT", entries: [{ names: ["a", "b"], text: "Ann" }, { names: ["c"], text: "Bob" }] },
    { licence: "ISC", entries: [{ names: ["z"], text: "Z" }] }
  ]);
});
