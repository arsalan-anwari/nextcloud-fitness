import { invoke } from "@tauri-apps/api/core";
import { change } from "./change";
import type { PlanSummary } from "./plans/catalog";

/** Counted by reps or timed by seconds, never both */
export interface PlanItem {
  exercise: string;
  sets: number;
  reps?: number;
  reps_max?: number;
  seconds?: number;
  seconds_max?: number;
  per_side?: boolean;
  weight_kg?: number;
  rest_seconds: number;
  note?: string;
}

export interface PlanExercise {
  id: string;
  name: string;
  primary_muscle: string;
  secondary_muscles?: string[];
  equipment: string;
  steps: string[];
  frames: string[];
  youtube_id?: string;
  attribution: string;
}

export interface PlanDay {
  name: string;
  /** The same letter is the same workout */
  letter: string;
  /** 1 is Monday */
  weekday: number;
  items: PlanItem[];
}

/** The published plan format, see plan.schema.json in the fitness-plans dataset */
export interface Plan extends PlanSummary {
  schema: 1;
  description?: string;
  goal?: "general" | "strength" | "gain" | "cut" | "endurance" | "mobility";
  license: string;
  author?: string;
  schedule: { days: PlanDay[] }[];
  exercises?: PlanExercise[];
  assets?: { path: string; sha256: string; size: number }[];
}

export interface PlanOverview {
  id: string;
  title: string;
  weeks: number;
  daysPerWeek: number;
  active: boolean;
}

/** null means the plan decides */
export interface ExerciseSettings {
  reps: number | null;
  weightKg: number | null;
  restSeconds: number | null;
}

export interface LoggedSet {
  id: string;
  /** Index in the workout's items */
  item: number;
  exercise: string;
  reps: number | null;
  seconds: number | null;
  weightKg: number | null;
  /** RFC 3339 with the UTC offset, such as 2026-12-29T08:00:00+01:00 */
  doneAt: string;
}

export interface WorkoutItem {
  /** Has the swap and the user's own settings applied */
  target: PlanItem;
  own: ExerciseSettings | null;
  /** The latest set of this exercise before this workout */
  last: LoggedSet | null;
  /** The planned exercise, null when it was not swapped */
  swappedFrom: string | null;
  skipped: boolean;
}

export interface Workout {
  week: number;
  day: number;
  name: string;
  letter: string;
  weekday: number;
  /** How many days from today it is planned, negative when that day is over */
  inDays: number;
  /** The user is doing it now */
  busy: boolean;
  items: WorkoutItem[];
  sets: LoggedSet[];
}

export interface PlannedDay {
  weekday: number;
  letter: string;
  done: boolean;
  missed: boolean;
}

export interface ActivePlan {
  roundId: string;
  planId: string;
  title: string;
  weeks: number;
  /** The week it is now */
  week: number;
  /** The weekday, null before the first week */
  today: number | null;
  /** The workouts of this week */
  days: PlannedDay[];
  done: number;
  total: number;
  /** The week and day of every finished workout */
  finished: [week: number, day: number][];
  /** To do now or next, null when the plan is over */
  workout: Workout | null;
}

export interface WorkoutRef {
  roundId: string;
  week: number;
  day: number;
}

export const listPlans = () => invoke<PlanOverview[]>("list_plans");

export const getPlan = (id: string) => invoke<Plan>("get_plan", { id });

/** Leave out the id to create a plan. Returns the id. */
export const savePlan = (plan: Omit<Plan, "id"> & { id?: string }) =>
  change<string>("save_plan", { plan });

export const deletePlan = (id: string) => change<void>("delete_plan", { id });

/** Makes the plan active. The training days are written like "1245", null leaves them to the plan. */
export const startPlan = (id: string, weekdays: string | null, nextWeek: boolean) =>
  change<void>("start_plan", { id, weekdays, nextWeek });

export const getActivePlan = () => invoke<ActivePlan | null>("get_active_plan");

/** Replaces all three settings */
export const saveExerciseSettings = (exercise: string, settings: ExerciseSettings) =>
  change<void>("save_exercise_settings", { exercise, ...settings }, true);

export const logSet = (set: WorkoutRef & Omit<LoggedSet, "id">) =>
  change<string>("log_set", { set }, true);

export const undoSet = (id: string) => change<void>("undo_set", { id }, true);

/** Swaps or skips an exercise in this workout only. The planned exercise undoes a swap. */
export const changeItem = (item: WorkoutRef & { item: number; exercise: string; skipped: boolean }) =>
  change<WorkoutItem>("change_item", { change: item }, true);

export const finishWorkout = ({ roundId, week, day }: WorkoutRef) =>
  change<void>("finish_workout", { roundId, week, day });
