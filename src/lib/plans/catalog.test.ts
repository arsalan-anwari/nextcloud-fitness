import { expect, test } from "vitest";
import { parseCatalog } from "./catalog";

const plan = {
  id: "starter-full-body",
  version: 1,
  title: "Starter full body",
  summary: "Three days a week",
  level: "beginner",
  weeks: 4,
  days_per_week: 3,
  path: "plans/starter-full-body/plan.json"
};

test("keeps valid plans and drops malformed ones", () => {
  const plans = [plan, { ...plan, weeks: "4" }, { ...plan, id: "../x" }, null];
  expect(parseCatalog({ schema: 1, plans })).toEqual([plan]);
});

test("drops a plan whose path leaves its own folder", () => {
  expect(parseCatalog({ schema: 1, plans: [{ ...plan, path: "../secret.json" }] })).toEqual([]);
});

test("rejects a catalog it does not understand", () => {
  expect(() => parseCatalog({ schema: 2, plans: [] })).toThrow("unsupported");
  expect(() => parseCatalog(null)).toThrow("unsupported");
});
