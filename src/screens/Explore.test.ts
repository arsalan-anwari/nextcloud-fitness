import { render } from "svelte/server";
import { afterEach, expect, test } from "vitest";
import { exploreFilters } from "../lib/exercises/filters.svelte";
import Explore from "./Explore.svelte";

afterEach(() => exploreFilters.clear());

test("the filter button tells how many filters are on, without the muscle from the body", () => {
  exploreFilters.area = "Chest";
  expect(render(Explore).body).toContain('aria-label="Filters"');
  exploreFilters.equipment = "Barbell";
  exploreFilters.search = "press";
  expect(render(Explore).body).toContain('aria-label="Filters, 2 on"');
  exploreFilters.search = " ";
  expect(render(Explore).body).toContain('aria-label="Filters, 1 on"');
});
