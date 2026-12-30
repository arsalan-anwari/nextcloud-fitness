import { beforeEach, expect, test, vi } from "vitest";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("./rest/timer.svelte", () => ({ restTimer: { start: vi.fn(), skip: vi.fn() } }));

import { invoke } from "@tauri-apps/api/core";
import { restTimer } from "./rest/timer.svelte";
import { describeTarget, resumeAt, Session } from "./session.svelte";
import type { ActivePlan, LoggedSet, PlanItem, Workout, WorkoutItem } from "./workouts";

const target = (exercise: string, rest: Partial<PlanItem> = {}): PlanItem => ({
  exercise,
  sets: 2,
  reps: 8,
  reps_max: 12,
  weight_kg: 40,
  rest_seconds: 90,
  ...rest
});
const item = (exercise: string, rest: Partial<WorkoutItem> = {}): WorkoutItem => ({
  target: target(exercise),
  own: null,
  last: null,
  swappedFrom: null,
  skipped: false,
  ...rest
});
const logged = (id: string, index: number, rest: Partial<LoggedSet> = {}): LoggedSet => ({
  id,
  item: index,
  exercise: "squat",
  reps: 10,
  seconds: null,
  weightKg: 42.5,
  doneAt: "2026-12-29T08:00:00+01:00",
  ...rest
});
const plank = target("plank", {
  reps: undefined,
  reps_max: undefined,
  weight_kg: undefined,
  seconds: 30,
  seconds_max: 45,
  per_side: true,
  rest_seconds: 0
});
const planned = { letter: "A", weekday: 2, inDays: 0, busy: false };
const start = (items: WorkoutItem[], sets: LoggedSet[] = []) =>
  new Session("round", { ...planned, week: 1, day: 2, name: "A", items, sets });
const answer = vi.mocked(invoke);

beforeEach(() => {
  vi.resetAllMocks();
  vi.spyOn(console, "error").mockImplementation(() => {});
});

test("describes reps, seconds and rest", () => {
  expect(describeTarget(target("squat"))).toBe("2 sets of 8-12 reps, rest 90 s");
  expect(describeTarget(plank)).toBe("2 sets of 30-45 s per side, no rest");
  expect(describeTarget(target("squat", { sets: 1, reps: 1, reps_max: undefined }))).toBe(
    "1 set of 1 rep, rest 90 s"
  );
  expect(describeTarget(plank, false)).toBe("2 sets per side, no rest");
});

test("a set starts from the last one of that exercise, otherwise from the plan", () => {
  expect(start([item("squat")]).suggestion).toEqual({ weight: "40", count: "8" });
  expect(start([item("squat", { last: logged("a", 0) })]).suggestion).toEqual({ weight: "42.5", count: "10" });
  const without = logged("a", 0, { weightKg: null });
  expect(start([item("squat", { last: without })]).suggestion.weight).toBe("");
  const today = start([item("squat", { last: without })], [logged("b", 0, { weightKg: 50 })]);
  expect(today.suggestion.weight).toBe("50");
  expect(start([item("plank", { target: plank })]).suggestion).toEqual({ weight: "", count: "30" });
});

test("resumes at the exercise of the latest set or the next open one", () => {
  const items = [item("squat"), item("row"), item("squat"), item("plank")];
  const at = (...done: number[]) => resumeAt(items, done.map((index) => logged("x", index)));
  expect([at(), at(1), at(1, 1), at(0, 0, 1, 1), at(3, 3)]).toEqual([0, 1, 2, 2, 0]);
  expect(at(0, 0, 1, 1, 2, 2, 3, 3)).toBe(3);
  items[2] = item("squat", { skipped: true });
  expect(at(1, 1)).toBe(3);
  expect(resumeAt(items.slice(0, 1), [logged("x", 3)])).toBe(0);
});

test("a reload shows the saved sets in the right exercise", () => {
  const items = [item("squat"), item("squat")];
  const session = start(items, [logged("a", 0), logged("b", 1), logged("c", 1), logged("d", 1)]);
  expect(session.rows.map((rows) => rows.map((row) => row.setId))).toEqual([["a", null], ["b", "c", "d"]]);
  expect(session.open).toEqual([{ name: "Squat", count: 1 }]);
});

test("saves a set with the typed values, starts the rest and undoes it", async () => {
  const session = start([item("squat")]);
  const [first, second] = session.rows[0];
  first.weight = "45,5";
  answer.mockResolvedValueOnce("new");
  await session.toggle(first);
  expect(answer).toHaveBeenCalledWith("log_set", {
    set: {
      roundId: "round",
      week: 1,
      day: 2,
      item: 0,
      exercise: "squat",
      reps: 8,
      seconds: null,
      weightKg: 45.5,
      doneAt: expect.any(String)
    }
  });
  expect(session.setOf(first)?.weightKg).toBe(45.5);
  expect(restTimer.start).toHaveBeenCalledExactlyOnceWith(90);
  expect([second.setId, session.suggestion.weight]).toEqual([null, "45.5"]);

  await session.toggle(first);
  expect(answer).toHaveBeenLastCalledWith("undo_set", { id: "new" });
  expect(first).toMatchObject({ setId: null, weight: "45.5", count: "8" });
  expect(session.sets).toEqual([]);
  expect(restTimer.skip).toHaveBeenCalledOnce();
});

test("a set is not done before it is saved, and a double tap saves it once", async () => {
  const session = start([item("squat")]);
  const [row] = session.rows[0];
  let save = (_: string) => {};
  answer.mockReturnValueOnce(new Promise((resolve) => (save = resolve)));
  const saving = session.toggle(row);
  await session.toggle(row);
  expect(session.setOf(row)).toBeUndefined();
  save("new");
  await saving;
  expect(session.setOf(row)?.id).toBe("new");
  expect(answer).toHaveBeenCalledOnce();
});

test("a failed save or undo changes nothing and says so", async () => {
  const session = start([item("squat")], [logged("a", 0)]);
  const [done, open] = session.rows[0];
  answer.mockRejectedValue("disk full");
  await session.toggle(open);
  expect(session.setOf(open)).toBeUndefined();
  expect(session.problem).toBe("Set 2 of Squat is not saved. Try again.");
  await session.toggle(done);
  expect(session.setOf(done)?.id).toBe("a");
  expect(session.problem).toBe("Set 1 of Squat is still saved. Try again.");
  expect(restTimer.start).not.toHaveBeenCalled();
  expect(restTimer.skip).not.toHaveBeenCalled();
});

test("wrong input is not saved", async () => {
  const session = start([item("squat")]);
  const [row] = session.rows[0];
  row.count = "";
  await session.toggle(row);
  expect(session.problem).toBe("Reps: enter a number from 1 to 1000.");
  row.weight = "heavy";
  await session.toggle(row);
  expect(session.problem).toBe("Weight: enter a number from 0 to 1000.");
  expect(answer).not.toHaveBeenCalled();
});

test("seconds are saved as seconds, without a weight", async () => {
  const session = start([item("plank", { target: plank })]);
  answer.mockResolvedValueOnce("new");
  await session.toggle(session.rows[0][0]);
  expect(session.sets[0]).toMatchObject({ reps: null, seconds: 30, weightKg: null });
});

test("skipping moves on and closes the open sets, unless it is not saved", async () => {
  const session = start([item("squat"), item("plank")]);
  answer.mockRejectedValueOnce("disk full");
  await session.skip();
  expect([session.index, session.item.skipped]).toEqual([0, false]);
  expect(session.problem).not.toBe("");

  answer.mockResolvedValueOnce(item("squat", { skipped: true }));
  await session.skip();
  expect(answer).toHaveBeenLastCalledWith("change_item", {
    change: { roundId: "round", week: 1, day: 2, item: 0, exercise: "squat", skipped: true }
  });
  expect(session.index).toBe(1);
  expect(session.open.map(({ name }) => name)).toEqual(["Plank"]);
});

test("a swap keeps the logged sets and starts the open ones again", async () => {
  const session = start([item("plank", { target: plank })], [logged("a", 0, { exercise: "plank", reps: null, seconds: 40 })]);
  const [done, open] = session.rows[0];
  open.weight = "10";
  answer.mockResolvedValueOnce(
    item("crunch", { target: { ...plank, exercise: "crunch" }, swappedFrom: "plank" })
  );
  await session.change("crunch", false);
  expect(session.setOf(done)?.exercise).toBe("plank");
  expect([open.weight, session.timed, session.suggestion.count]).toEqual([null, false, ""]);

  open.count = "15";
  answer.mockResolvedValueOnce("b");
  await session.toggle(open);
  expect(session.sets[1]).toMatchObject({ exercise: "crunch", reps: 15, seconds: null });
  expect(start(session.items, session.sets).timed).toBe(false);
});

test("a swapped exercise counts seconds when it is held, or the way it was logged last", () => {
  const swapped = (exercise: string, last: LoggedSet | null = null) =>
    start([item(exercise, { swappedFrom: "squat", last })]).timed;
  expect(swapped("plank")).toBe(true);
  expect(swapped("push-up")).toBe(false);
  expect(swapped("push-up", logged("a", 0, { exercise: "push-up", reps: null, seconds: 30 }))).toBe(true);
});

/** What the database has now, after a sync */
function now(workout: Partial<Workout> | null, rest: Partial<ActivePlan> = {}, days = 2) {
  const active = workout && { ...planned, week: 1, day: 2, name: "A", items: [], sets: [], ...workout };
  answer.mockImplementation(async (command) => {
    if (command === "get_active_plan") return { roundId: "round", planId: "p", workout: active, finished: [], ...rest };
    if (command === "get_plan") return { weeks: 2, schedule: [{ days: Array(days).fill({}) }] };
    if (command === "log_set") return "mine";
  });
}
const ids = (session: Session, index = 0) => session.rows[index].map((row) => row.setId);

test("a set from another phone is done here, next to what the user is typing", async () => {
  const session = start([item("squat"), item("row")]);
  const [first, second] = session.rows[0];
  first.count = "7";
  now({ items: [item("squat"), item("row")], sets: [logged("other", 0)] });
  await session.refresh();
  expect(ids(session)).toEqual([null, "other"]);
  expect([first.weight, first.count, session.rows[0][0] === first]).toEqual(["40", "7", true]);
  expect(session.setOf(second)?.weightKg).toBe(42.5);
  expect(restTimer.start).not.toHaveBeenCalled();

  now({ items: [item("squat"), item("row")], sets: [logged("other", 0), logged("third", 0)] });
  await session.refresh();
  expect(ids(session)).toEqual([null, "other", "third"]);
  expect(first.count).toBe("7");

  now({ items: [item("squat"), item("row")], sets: [logged("third", 0)] });
  await session.refresh();
  expect(ids(session)).toEqual([null, "third"]);
});

test("a set from another phone does not take the row with the cursor", async () => {
  const session = start([item("squat")]);
  session.editing = session.rows[0][0];
  now({ items: [item("squat")], sets: [logged("other", 0)] });
  await session.refresh();
  expect(ids(session)).toEqual([null, "other"]);
});

test("a skip and a swap from another phone show in place", async () => {
  const session = start([item("squat"), item("row")]);
  session.go(1);
  session.rows[1][0].count = "7";
  now({ items: [item("squat", { skipped: true }), item("crunch", { swappedFrom: "row" })] });
  await session.refresh();
  expect([session.index, session.items[0].skipped, session.item.target.exercise]).toEqual([1, true, "crunch"]);
  expect([session.rows[1][0].count, session.notice]).toEqual([null, null]);
});

test("an answer from before a set was saved does not remove it", async () => {
  const session = start([item("squat")]);
  now({ items: [item("squat")], sets: [logged("mine", 0)] });
  const old = Promise.withResolvers<unknown>();
  answer.mockReturnValueOnce(old.promise);
  const refreshing = session.refresh();
  await session.toggle(session.rows[0][0]);
  old.resolve({ roundId: "round", planId: "p", workout: { week: 1, day: 2, items: [item("squat")], sets: [] } });
  await refreshing;
  expect(ids(session)).toEqual(["mine", null]);
});

test("a change during a save is shown after it, and the set is there once", async () => {
  const session = start([item("squat")]);
  now({ items: [item("squat")], sets: [logged("mine", 0), logged("other", 0)] });
  const saving = session.toggle(session.rows[0][0]);
  await session.refresh();
  await saving;
  await vi.waitFor(() => expect(ids(session)).toEqual(["mine", "other"]));
});

test("an edited plan keeps the exercise on the screen where it is now", async () => {
  const session = start([item("squat"), item("row")]);
  session.go(1);
  session.rows[1][0].count = "7";
  now({ items: [item("plank"), item("squat"), item("row")] });
  await session.refresh();
  expect([session.index, session.item.target.exercise, session.rows[2][0].count]).toEqual([2, "row", "7"]);
  expect([session.rows.length, session.problem]).toEqual([3, ""]);

  now({ items: [item("squat", { target: target("squat", { sets: 1 }) })] });
  await session.refresh();
  expect([session.index, session.rows.length, session.rows[0].length]).toEqual([0, 1, 1]);
  expect(session.problem).toBe("Row is no longer in your plan.");
});

test("says why this is not the current workout any more", async () => {
  const session = start([item("squat")]);
  const cases: [Partial<Workout> | null, Partial<ActivePlan>, number, string, boolean][] = [
    [{ week: 2, day: 1 }, { finished: [[1, 2]] }, 2, "Finished on your other phone", true],
    [{ week: 2, day: 1, inDays: 3 }, { finished: [[1, 2]] }, 2, "Finished on your other phone", false],
    [null, { finished: [[1, 2]] }, 2, "Finished on your other phone", false],
    [{ week: 2, day: 1 }, { finished: [[1, 1]] }, 1, "Your plan has changed", true],
    [{ week: 1, day: 2 }, { roundId: "another" }, 2, "Stopped on your other phone", true]
  ];
  for (const [workout, rest, days, text, next] of cases) {
    now(workout, rest, days);
    await session.refresh();
    expect(session.notice).toEqual({ text, next });
  }
  answer.mockResolvedValueOnce(null);
  await session.refresh();
  expect(session.notice).toEqual({ text: "Stopped on your other phone", next: false });
  expect(session.item.target.exercise).toBe("squat");
});

test("another day does not take this workout away", async () => {
  const session = start([item("squat")]);
  now({ week: 2, day: 1 });
  await session.refresh();
  expect([session.notice, session.item.target.exercise]).toEqual([null, "squat"]);
});

test("the notice goes away when a set makes this the current workout again", async () => {
  const session = start([item("squat")]);
  now({}, { roundId: "another" });
  await session.refresh();
  now({ items: [item("squat")], sets: [logged("mine", 0)] });
  await session.toggle(session.rows[0][0]);
  await vi.waitFor(() => expect(session.notice).toBeNull());
  expect(ids(session)).toEqual(["mine", null]);
});

test("finishing here gives no notice", async () => {
  const session = start([item("squat")]);
  now({ week: 2, day: 1 });
  await session.finish();
  await session.refresh();
  expect(session.notice).toBeNull();
});
