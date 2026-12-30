import { expect, test } from "vitest";
import { exercises } from "../exercises/exercises";
import type { Plan, PlanItem } from "../workouts";
import {
  copyTitle,
  copyWeek,
  emptyPlan,
  findProblems,
  itemProblem,
  move,
  newItem,
  newWorkout,
  nextLetter,
  planDay,
  removeWorkout,
  summarize,
  toDraft,
  toItem,
  toPlan,
  type NewPlan
} from "./draft";

const bench: PlanItem = {
  exercise: "bench-press",
  sets: 3,
  reps: 8,
  reps_max: 12,
  weight_kg: 40,
  rest_seconds: 90,
  note: "Slow"
};
const plank: PlanItem = { exercise: "plank", sets: 2, seconds: 30, seconds_max: 45, per_side: true, rest_seconds: 0 };

const library: Plan = {
  schema: 1,
  id: "library",
  version: 4,
  title: "Library",
  summary: "From the library",
  level: "advanced",
  goal: "strength",
  weeks: 3,
  days_per_week: 2,
  license: "CC-BY-4.0",
  author: "Someone",
  schedule: [
    {
      days: [
        { name: "Push", letter: "A", weekday: 5, items: [bench, plank] },
        { name: "Workout B", letter: "B", weekday: 2, items: [plank] }
      ]
    },
    { days: [{ name: "Pull", letter: "C", weekday: 1, items: [plank] }] }
  ]
};

const json = (value: unknown) => JSON.parse(JSON.stringify(value));

/** The rules of Plan::check in src-tauri/src/plan.rs for the parts the builder writes */
function brokenRules(plan: NewPlan) {
  const broken: string[] = [];
  const range = (name: string, value: number | undefined, min: number, max: number, whole = true) => {
    if (value === undefined) return;
    const valid = typeof value === "number" && value >= min && value <= max && (!whole || Number.isInteger(value));
    if (!valid) broken.push(`${name}: ${value}`);
  };
  const { schema, version, title, summary, weeks, days_per_week, schedule } = json(plan) as Plan;
  range("schema", schema, 1, 1);
  range("version", version, 1, 2 ** 32 - 1);
  range("title", [...title].length, 1, 60);
  range("summary", [...summary].length, 1, 200);
  range("weeks", weeks, 1, 52);
  range("days_per_week", days_per_week, 1, 7);
  range("schedule", schedule.length, 1, Infinity);
  for (const { days } of schedule) {
    range("days", days.length, 1, 7);
    if (new Set(days.map(({ weekday }) => weekday)).size < days.length) broken.push("one weekday twice");
    for (const { name, letter, weekday, items } of days) {
      range("weekday", weekday, 1, 7);
      if (!/^[A-Z]$/.test(letter)) broken.push(`letter: ${letter}`);
      range("day name", [...name].length, 1, 40);
      range("items", items.length, 1, Infinity);
      for (const item of items) {
        if (!/^(?=.{1,64}$)[a-z0-9]+(-[a-z0-9]+)*$/.test(item.exercise)) broken.push(item.exercise);
        if ((item.reps === undefined) === (item.seconds === undefined)) broken.push("reps or seconds");
        range("sets", item.sets, 1, 20);
        range("reps", item.reps, 1, 100);
        range("reps_max", item.reps_max, (item.reps ?? 100) + 1, 100);
        range("seconds", item.seconds, 1, 7200);
        range("seconds_max", item.seconds_max, (item.seconds ?? 7200) + 1, 7200);
        range("weight_kg", item.weight_kg, 0, 1000, false);
        range("rest_seconds", item.rest_seconds, 0, 900);
      }
    }
  }
  return broken;
}

test("a built 4 week plan passes the rules in plan.rs", () => {
  const draft = toDraft(emptyPlan);
  draft.title = "  Mine ";
  const [week] = draft.weeks;
  week.workouts[0].name = "Push";
  week.workouts[0].items = exercises.map(newItem);
  week.workouts.push({ ...newWorkout(nextLetter(week)), name: " ", items: [newItem(exercises[0])] });
  planDay(week, 4, "B");
  planDay(week, 6, "A");
  for (let i = 0; i < 3; i++) draft.weeks.push(copyWeek(week));
  planDay(draft.weeks[3], 6, null);

  expect(findProblems(draft)).toEqual([]);
  const plan = toPlan(emptyPlan, draft);
  expect(brokenRules(plan)).toEqual([]);
  expect(plan).toMatchObject({ title: "Mine", weeks: 4, days_per_week: 3 });
  const days = plan.schedule.map((week) => week.days.map(({ name, letter, weekday }) => `${name} ${letter}${weekday}`));
  expect(days[0]).toEqual(["Push A1", "Workout B B4", "Push A6"]);
  expect(days[3]).toEqual(["Push A1", "Workout B B4"]);
  expect(brokenRules({ ...plan, title: "" })).toEqual(["title: 0"]);
});

test("editing keeps what the builder does not show and writes out repeated weeks", () => {
  const { schedule } = library;
  expect(json(toPlan(library, toDraft(library)))).toEqual({
    ...library,
    schedule: [schedule[0], schedule[1], schedule[0]]
  });
});

test("a workout can be on several days and moves without losing its place", () => {
  const [week] = toDraft(library).weeks;
  expect(week.workouts.map(({ letter, name }) => [letter, name])).toEqual([["A", "Push"], ["B", ""]]);
  planDay(week, 5, "B");
  planDay(week, 7, "A");
  expect(week.days).toEqual([
    { weekday: 5, letter: "B" },
    { weekday: 2, letter: "B" },
    { weekday: 7, letter: "A" }
  ]);
  planDay(week, 1, null);
  removeWorkout(week, week.workouts[1]);
  expect([week.days, week.workouts.length, nextLetter(week)]).toEqual([[{ weekday: 7, letter: "A" }], 1, "B"]);
});

test("a copied week is separate from the original", () => {
  const { weeks } = toDraft(library);
  const week = copyWeek(weeks[0]);
  week.workouts[0].items[0].sets = 9;
  week.workouts[0].items.pop();
  week.workouts.pop();
  week.days[0].weekday = 7;

  expect(weeks[0].workouts.map(({ items }) => items.map(({ sets }) => sets))).toEqual([[3, 2], [2]]);
  expect(weeks[0].days[0].weekday).toBe(5);
  const keys = [weeks[0].workouts[0], week.workouts[0]].flatMap(({ key, items }) => [key, ...items.map((item) => item.key)]);
  expect(new Set(keys).size).toBe(keys.length);
});

test("a new exercise counts seconds when it is held or kept up", () => {
  const timed = exercises.filter((exercise) => newItem(exercise).timed && exercise.type === "strength");
  expect(timed.map(({ id }) => id).sort()).toEqual(["farmer-carry", "hollow-body-hold", "plank", "side-plank", "wall-sit"]);
});

test("move changes the order", () => {
  const list = ["a", "b", "c"];
  move(list, 2, 1);
  expect(list).toEqual(["a", "c", "b"]);
  move(list, 0, 1);
  expect(list).toEqual(["c", "a", "b"]);
});

test("summary line", () => {
  expect(summarize(bench)).toBe("3 x 8-12, 40 kg, rest 90 s");
  expect(summarize(plank)).toBe("2 x 30-45 s per side, no rest");
  expect(summarize({ exercise: "dip", sets: 1, reps: 5, rest_seconds: 60 })).toBe("1 x 5, rest 60 s");
});

test("the same lowest and highest reps is one number", () => {
  const item = { ...newItem(exercises[0]), timed: false, from: 10, to: 10 };
  expect(json(toItem(item))).toEqual({ exercise: exercises[0].id, sets: 3, reps: 10, rest_seconds: 90 });
});

test("problems point to the place to fix", () => {
  const draft = toDraft(library);
  draft.title = " ";
  draft.weeks[1].workouts[0].items = [];
  planDay(draft.weeks[0], 2, null);
  const [item] = draft.weeks[2].workouts[1].items;
  item.from = 50;
  expect(findProblems(draft)).toEqual([
    { target: "plan-name", message: "Give your plan a name" },
    { target: `${draft.weeks[0].key}-days`, week: 0, message: "Put workout B on a day" },
    { target: `${draft.weeks[1].workouts[0].key}-add`, week: 1, message: "Add an exercise to this workout" },
    { target: item.key, week: 2, message: "Enter 50 or more as the highest seconds" }
  ]);
  for (const field of ["sets", "from", "rest"]) expect(itemProblem({ ...item, to: null, [field]: null })).not.toBe("");
});

test("a copied title stays within the limit", () => {
  expect(copyTitle("Upper body")).toBe("Upper body copy");
  expect([...copyTitle("💪".repeat(60))]).toHaveLength(60);
});
