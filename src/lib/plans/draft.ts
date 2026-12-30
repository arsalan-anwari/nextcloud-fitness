import { exercises, type Exercise } from "../exercises/exercises";
import type { Plan, PlanDay, PlanItem } from "../workouts";
import { workoutName, workoutTitle } from "./week";

export const MAX_WEEKS = 52;
export const MAX_TITLE = 60;
export const MAX_DAY_NAME = 40;

export type NewPlan = Omit<Plan, "id"> & { id?: string };

/** A number is null while its field is empty or wrong */
export interface DraftItem extends Pick<PlanItem, "exercise" | "per_side" | "note"> {
  key: string;
  sets: number | null;
  timed: boolean;
  from: number | null;
  to: number | null;
  weight: number | null;
  rest: number | null;
}

export interface DraftWorkout {
  key: string;
  letter: string;
  /** Empty means "Workout A" */
  name: string;
  items: DraftItem[];
}

export interface DraftWeek {
  key: string;
  workouts: DraftWorkout[];
  /** Keep their order, because finished workouts are remembered by their place in it */
  days: Pick<PlanDay, "weekday" | "letter">[];
}

export interface Draft {
  title: string;
  weeks: DraftWeek[];
}

export interface Problem {
  /** The id of the element to fix */
  target: string;
  week?: number;
  message: string;
}

export const emptyPlan: NewPlan = {
  schema: 1,
  version: 1,
  title: "",
  summary: "Made in the app",
  level: "beginner",
  weeks: 1,
  days_per_week: 1,
  license: "CC0-1.0",
  schedule: [{ days: [{ name: "Workout A", letter: "A", weekday: 1, items: [] }] }]
};

let lastKey = 0;
const newKey = () => `draft-${++lastKey}`;

export const newWorkout = (letter: string): DraftWorkout => ({ key: newKey(), letter, name: "", items: [] });

export const newWeek = (): DraftWeek => ({
  key: newKey(),
  workouts: [newWorkout("A")],
  days: [{ weekday: 1, letter: "A" }]
});

export const nextLetter = ({ workouts }: DraftWeek) =>
  [..."ABCDEFGHIJKLMNOPQRSTUVWXYZ"].find((letter) => workouts.every((workout) => workout.letter !== letter))!;

/** null makes it a rest day */
export function planDay({ days }: DraftWeek, weekday: number, letter: string | null) {
  const index = days.findIndex((day) => day.weekday === weekday);
  if (letter === null) {
    if (index >= 0) days.splice(index, 1);
  } else if (index >= 0) days[index].letter = letter;
  else days.push({ weekday, letter });
}

export function removeWorkout(week: DraftWeek, { letter }: DraftWorkout) {
  week.workouts = week.workouts.filter((workout) => workout.letter !== letter);
  week.days = week.days.filter((day) => day.letter !== letter);
}

export const targetFor = (timed: boolean) => (timed ? { from: 30, to: null } : { from: 8, to: 12 });

const HELD = ["farmer-carry", "hollow-body-hold", "plank", "side-plank", "wall-sit"];

export const isTimed = ({ id, type }: Pick<Exercise, "id" | "type">) => type !== "strength" || HELD.includes(id);

export function newItem(exercise: Exercise): DraftItem {
  const timed = isTimed(exercise);
  return { key: newKey(), exercise: exercise.id, sets: 3, timed, ...targetFor(timed), weight: null, rest: 90 };
}

export const copyWeek = ({ workouts, days }: DraftWeek): DraftWeek => ({
  key: newKey(),
  workouts: workouts.map((workout) => ({
    ...workout,
    key: newKey(),
    items: workout.items.map((item) => ({ ...item, key: newKey() }))
  })),
  days: days.map((day) => ({ ...day }))
});

export function move<T>(list: T[], from: number, to: number) {
  list.splice(to, 0, ...list.splice(from, 1));
}

/** A schedule shorter than the plan repeats */
export const planWeeks = ({ weeks, schedule }: Pick<Plan, "weeks" | "schedule">) =>
  Array.from({ length: weeks }, (_, week) => schedule[week % schedule.length]);

export const copyTitle = (title: string) =>
  `${[...title].slice(0, MAX_TITLE - " copy".length).join("").trimEnd()} copy`;

function toDraftItem(item: PlanItem): DraftItem {
  const { exercise, per_side, note, sets, reps, reps_max, seconds, seconds_max, weight_kg, rest_seconds } = item;
  return {
    key: newKey(),
    exercise,
    per_side,
    note,
    sets,
    timed: seconds !== undefined,
    from: seconds ?? reps ?? null,
    to: seconds_max ?? reps_max ?? null,
    weight: weight_kg ?? null,
    rest: rest_seconds
  };
}

export function toItem({ exercise, per_side, note, sets, timed, from, to, weight, rest }: DraftItem) {
  const max = to !== null && from !== null && to > from ? to : undefined;
  return {
    exercise,
    sets,
    ...(timed ? { seconds: from, seconds_max: max } : { reps: from, reps_max: max }),
    per_side,
    weight_kg: weight ?? undefined,
    rest_seconds: rest,
    note
  } as PlanItem;
}

export const toDraft = (plan: NewPlan): Draft => ({
  title: plan.title,
  weeks: planWeeks(plan).map(({ days }) => ({
    key: newKey(),
    workouts: days
      .filter((day, index) => days.findIndex(({ letter }) => letter === day.letter) === index)
      .map(({ letter, name, items }) => ({
        key: newKey(),
        letter,
        name: workoutName(name),
        items: items.map(toDraftItem)
      }))
      .sort((a, b) => a.letter.localeCompare(b.letter)),
    days: days.map(({ weekday, letter }) => ({ weekday, letter }))
  }))
});

/** Everything the builder does not edit comes from the original plan */
export const toPlan = (original: NewPlan, { title, weeks }: Draft): NewPlan => ({
  ...original,
  title: title.trim(),
  weeks: weeks.length,
  days_per_week: Math.max(...weeks.map(({ days }) => days.length)),
  schedule: weeks.map(({ workouts, days }) => ({
    days: days.map(({ weekday, letter }) => {
      const { name, items } = workouts.find((workout) => workout.letter === letter)!;
      return { name: name.trim() || workoutTitle(letter), letter, weekday, items: items.map(toItem) };
    })
  }))
});

export function itemProblem({ sets, timed, from, to, rest }: DraftItem) {
  if (sets === null) return "Enter how many sets";
  if (from === null) return timed ? "Enter how many seconds" : "Enter how many reps";
  if (to !== null && to < from) return `Enter ${from} or more as the highest ${timed ? "seconds" : "reps"}`;
  if (rest === null) return "Enter the rest time";
  return "";
}

export function findProblems({ title, weeks }: Draft): Problem[] {
  const inWeeks = weeks.flatMap(({ key, workouts, days }, week) => {
    const idle = workouts.find(({ letter }) => !days.some((day) => day.letter === letter));
    const message = idle ? `Put workout ${idle.letter} on a day` : "";
    return [
      { target: `${key}-days`, week, message },
      ...workouts.flatMap(({ key, items }) =>
        items.length === 0
          ? [{ target: `${key}-add`, week, message: "Add an exercise to this workout" }]
          : items.map((item) => ({ target: item.key, week, message: itemProblem(item) }))
      )
    ];
  });
  const name = { target: "plan-name", message: title.trim() ? "" : "Give your plan a name" };
  return [name, ...inWeeks].filter(({ message }) => message);
}

export function summarize(item: PlanItem) {
  const { sets, reps, reps_max, seconds, seconds_max, per_side, weight_kg, rest_seconds } = item;
  const max = reps_max ?? seconds_max;
  const amount = `${reps ?? seconds}${max ? `-${max}` : ""}${seconds ? " s" : ""}`;
  return [
    `${sets} x ${amount}${per_side ? " per side" : ""}`,
    weight_kg !== undefined && `${weight_kg} kg`,
    rest_seconds ? `rest ${rest_seconds} s` : "no rest"
  ]
    .filter(Boolean)
    .join(", ");
}

const count = (amount: number, word: string) => `${amount} ${word}${amount === 1 ? "" : "s"}`;

export const planLength = (weeks: number, daysPerWeek: number) =>
  `${count(weeks, "week")}, ${count(daysPerWeek, "day")} a week`;

export const exerciseName = (id: string, own: Plan["exercises"] = []) =>
  [...own, ...exercises].find((exercise) => exercise.id === id)?.name ?? id;
