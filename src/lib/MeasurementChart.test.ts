import { render } from "svelte/server";
import { expect, test } from "vitest";
import { DAY } from "./chart";
import type { Entry } from "./history.svelte";
import MeasurementChart from "./MeasurementChart.svelte";

const entry = (daysAgo: number): Entry => {
  const time = Date.now() - daysAgo * DAY;
  return { id: String(daysAgo), metric: "weight", value: 82, measuredAt: new Date(time).toISOString(), time };
};
const show = (entries: Entry[], range: string) =>
  render(MeasurementChart, { props: { metric: "weight", entries, range } }).body;

test.each([
  ["nothing logged", [], "quarter"],
  ["nothing logged, all time", [], "all"],
  ["only older entries", [entry(200)], "month"]
])("%s: an empty chart without values or a slider", (_, entries, range) => {
  const body = show(entries, range);
  expect(body).toMatch(/Weight, [^<]*: no entries\./);
  expect(body).toContain("<svg");
  expect(body).not.toMatch(/NaN|Infinity|role="slider"|tabular-nums"><span| kg/);
});

test("a chart with an entry shows its value and the slider", () => {
  expect(show([entry(1)], "quarter")).toMatch(/82 kg[^]*role="slider"/);
});
