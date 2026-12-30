import { expect, test } from "vitest";
import type { PlannedDay, Workout } from "../workouts";
import { describeToday, sameDays, weekWorkouts, workoutName } from "./week";

const day = (weekday: number, letter: string) => ({ name: `Workout ${letter}`, letter, weekday, items: [] });

test("every workout is listed once with its days", () => {
  const week = weekWorkouts([day(5, "A"), day(2, "B"), day(1, "A")]);
  expect(week.map(({ letter, weekdays }) => [letter, weekdays])).toEqual([["A", [1, 5]], ["B", [2]]]);
});

test("the days can be chosen when every week has the same ones", () => {
  const week = (...weekdays: number[]) => ({ days: weekdays.map((weekday) => day(weekday, "A")) });
  expect(sameDays({ schedule: [week(1, 4), week(4, 1)] })).toEqual([1, 4]);
  expect(sameDays({ schedule: [week(1, 4), week(1, 5)] })).toBeNull();
  expect(sameDays({ schedule: [week(1, 4), week(1)] })).toBeNull();
});

test("a name that says no more than the letter is not shown", () => {
  expect(["Workout B", "Day 12", "C", "Push", "Day off"].map(workoutName)).toEqual(["", "", "", "Push", "Day off"]);
});

test("Home tells a workout day from a rest day", () => {
  const planned = (weekday: number, rest: Partial<PlannedDay> = {}) =>
    ({ weekday, letter: "B", done: false, missed: false, ...rest });
  const about = (weekday: number, inDays: number, days: PlannedDay[], rest: Partial<Workout> = {}, today = 3) =>
    describeToday({ today, days, workout: { letter: "B", weekday, inDays, busy: false, ...rest } as Workout });
  const rest = (next: string) => ({ title: "Rest day", next, now: false });
  const now = { title: "Workout B", next: "", now: true };

  expect(about(3, 0, [planned(3)])).toEqual(now);
  expect(about(2, -1, [planned(2)], { busy: true })).toEqual(now);
  expect(about(4, 1, [planned(4)])).toEqual(rest("Tomorrow: Workout B"));
  expect(about(6, 3, [planned(6)])).toEqual(rest("Saturday: Workout B"));
  expect(about(2, -1, [planned(2, { missed: true })])).toEqual(rest("Missed Tuesday: Workout B"));
  expect(about(1, -2, [planned(1)])).toEqual(rest("Monday: Workout B"));
  expect(about(5, 9, [planned(1)])).toEqual(rest("In 9 days: Workout B"));
  expect(about(4, 1, [planned(3, { done: true })])).toEqual({ ...rest("Tomorrow: Workout B"), title: "Done for today" });
  expect(describeToday({ workout: null, days: [], today: 3 }).title).toBe("Plan finished");
});
