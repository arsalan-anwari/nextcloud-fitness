import type { ActivePlan, Plan, PlanDay } from "../workouts";

export const WEEKDAYS = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"];

/** 1 is Monday */
export const weekdayName = (weekday: number) => WEEKDAYS[weekday - 1];

export const workoutTitle = (letter: string) => `Workout ${letter}`;

/** Empty when the name says no more than the letter */
export const workoutName = (name: string) => (/^(Workout [A-Z]|[A-Z]|Day \d+)$/.test(name) ? "" : name);

export const byWeekday = (a: { weekday: number }, b: { weekday: number }) => a.weekday - b.weekday;

/** Every workout of a week once, with the days it is on */
export function weekWorkouts(days: PlanDay[]) {
  const sorted = days.toSorted(byWeekday);
  return [...new Set(sorted.map(({ letter }) => letter))].sort().map((letter) => {
    const same = sorted.filter((day) => day.letter === letter);
    return { ...same[0], weekdays: same.map(({ weekday }) => weekday) };
  });
}

/** The training days when they are the same in every week, otherwise null */
export function sameDays({ schedule }: Pick<Plan, "schedule">) {
  const [first, ...rest] = schedule.map(({ days }) => days.map(({ weekday }) => weekday).sort());
  return rest.every((days) => days.join() === first.join()) ? first : null;
}

/** What Home says about today, and about the workout after it */
export function describeToday({ workout, days, today }: Pick<ActivePlan, "workout" | "days" | "today">) {
  if (!workout) return { title: "Plan finished", next: "", now: false };
  const { inDays, weekday, busy } = workout;
  const name = workoutTitle(workout.letter);
  if (busy || inDays === 0) return { title: name, next: "", now: true };
  const missed = inDays < 0 && days.some((day) => day.weekday === weekday && day.missed);
  const day = inDays === 1 ? "Tomorrow" : inDays > 6 ? `In ${inDays} days` : weekdayName(weekday);
  return {
    title: days.some((day) => day.weekday === today) ? "Done for today" : "Rest day",
    next: `${missed ? "Missed " : ""}${day}: ${name}`,
    now: false
  };
}
