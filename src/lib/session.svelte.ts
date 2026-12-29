import { capitalize, exercises } from "./exercises/exercises";
import { restTimer } from "./rest/timer.svelte";
import { toRfc3339 } from "./ui/datetime";
import { readNumber } from "./ui/number";
import {
  changeItem,
  finishWorkout,
  getActivePlan,
  getPlan,
  logSet,
  undoSet,
  type LoggedSet,
  type PlanExercise,
  type PlanItem,
  type Workout,
  type WorkoutItem
} from "./workouts";

interface Row {
  /** null while the set is open */
  setId: string | null;
  /** What the user typed, null shows the suggestion */
  weight: string | null;
  count: string | null;
  busy: boolean;
}

const WEIGHT = { min: 0, max: 1000, decimals: 2 };
const REPS = { min: 1, max: 1000, decimals: 0 };
const SECONDS = { min: 1, max: 7200, decimals: 0 };

export const plural = (count: number, word: string) => `${count} ${word}${count === 1 ? "" : "s"}`;

export function describeTarget(target: PlanItem, timed = target.seconds !== undefined) {
  const [least, most] = timed ? [target.seconds, target.seconds_max] : [target.reps, target.reps_max];
  const range = least && ` of ${most ? `${least}-${most}` : least} ${timed ? "s" : least === 1 && !most ? "rep" : "reps"}`;
  const rest = target.rest_seconds ? `rest ${target.rest_seconds} s` : "no rest";
  return `${plural(target.sets, "set")}${range ?? ""}${target.per_side ? " per side" : ""}, ${rest}`;
}

/** The exercise of the latest set, or the first open one after it */
export function resumeAt(items: WorkoutItem[], sets: LoggedSet[]) {
  const last = Math.min(sets.at(-1)?.item ?? 0, items.length - 1);
  const open = items.flatMap(({ skipped, target }, index) =>
    !skipped && sets.filter((set) => set.item === index).length < target.sets ? [index] : []
  );
  return open.find((index) => index >= last) ?? open[0] ?? last;
}

export class Session {
  readonly name: string;
  index = $state(0);
  problem = $state("");
  items = $state.raw<WorkoutItem[]>([]);
  /** In the order they were done */
  sets = $state.raw<LoggedSet[]>([]);
  rows = $state<Row[][]>([]);
  #timed = $state<Record<number, boolean>>({});
  #changing = false;
  #ref;
  #planExercises;

  constructor(roundId: string, workout: Workout, planExercises: PlanExercise[] = []) {
    this.name = workout.name;
    this.items = workout.items;
    this.sets = workout.sets;
    this.index = resumeAt(workout.items, workout.sets);
    this.rows = workout.items.map(({ target }, index) => {
      const ids = workout.sets.filter((set) => set.item === index).map((set) => set.id);
      return Array.from({ length: Math.max(target.sets, ids.length) }, (_, row) => ({
        setId: ids[row] ?? null,
        weight: null,
        count: null,
        busy: false
      }));
    });
    this.#ref = { roundId, week: workout.week, day: workout.day };
    this.#planExercises = planExercises;
  }

  static async load() {
    const active = await getActivePlan();
    if (!active?.workout) throw new Error("there is no workout to do");
    const plan = await getPlan(active.planId);
    return new Session(active.roundId, active.workout, plan.exercises);
  }

  get item() {
    return this.items[this.index];
  }

  get timed() {
    const { target, swappedFrom } = this.item;
    const planned = target.seconds !== undefined;
    if (!swappedFrom) return planned;
    const last = this.#lastSet(this.item);
    return this.#timed[this.index] ?? (last ? last.seconds !== null : planned);
  }

  set timed(timed: boolean) {
    this.#timed[this.index] = timed;
    for (const row of this.rows[this.index]) row.count = null;
  }

  /** What an open set starts with */
  get suggestion() {
    const { target } = this.item;
    const last = this.#lastSet(this.item);
    const count = this.timed ? (last?.seconds ?? target.seconds) : (last?.reps ?? target.reps);
    const weight = last ? last.weightKg : target.weight_kg;
    return { weight: weight?.toString() ?? "", count: count?.toString() ?? "" };
  }

  /** Exercises with open sets, without the skipped ones */
  get open() {
    return this.items.flatMap(({ target, skipped }, index) => {
      const count = this.rows[index].filter((row) => !row.setId).length;
      return skipped || count === 0 ? [] : [{ name: this.exerciseName(target.exercise), count }];
    });
  }

  planExercise(id: string) {
    return this.#planExercises.find((exercise) => exercise.id === id);
  }

  exerciseName(id: string) {
    const known = exercises.find((exercise) => exercise.id === id) ?? this.planExercise(id);
    return known?.name ?? capitalize(id.replaceAll("-", " "));
  }

  setOf(row: Row) {
    return this.sets.find((set) => set.id === row.setId);
  }

  go(index: number) {
    this.index = index;
    this.problem = "";
  }

  /** Saves an open set, or undoes a saved one */
  async toggle(row: Row) {
    if (row.busy) return;
    row.busy = true;
    this.problem = "";
    const set = this.setOf(row);
    const number = this.rows[this.index].indexOf(row) + 1;
    const label = `Set ${number} of ${this.exerciseName(this.item.target.exercise)}`;
    try {
      await (set ? this.#undo(row, set) : this.#log(row));
    } catch (error) {
      console.error(error);
      this.problem = `${label} is ${set ? "still" : "not"} saved. Try again.`;
    }
    row.busy = false;
  }

  async change(exercise: string, skipped: boolean) {
    if (this.#changing) return false;
    this.#changing = true;
    this.problem = "";
    const index = this.index;
    const swapped = exercise !== this.item.target.exercise;
    try {
      const item = await changeItem({ ...this.#ref, item: index, exercise, skipped });
      this.items = this.items.with(index, item);
      if (swapped) {
        delete this.#timed[index];
        for (const row of this.rows[index]) row.weight = row.count = null;
      }
      return true;
    } catch (error) {
      console.error(error);
      this.problem = "The exercise is not changed. Try again.";
      return false;
    } finally {
      this.#changing = false;
    }
  }

  async skip() {
    const index = this.index;
    const skipped = await this.change(this.item.target.exercise, true);
    if (skipped && this.index === index && index < this.items.length - 1) this.go(index + 1);
  }

  async finish() {
    await finishWorkout(this.#ref);
    restTimer.skip();
  }

  #lastSet({ target, last }: WorkoutItem) {
    return this.sets.findLast((set) => set.exercise === target.exercise) ?? last;
  }

  async #log(row: Row) {
    const { target } = this.item;
    const timed = this.timed;
    const weight = readNumber(row.weight ?? this.suggestion.weight, WEIGHT);
    const count = readNumber(row.count ?? this.suggestion.count, timed ? SECONDS : REPS);
    if (weight.error || count.value === null) {
      const { min, max } = timed ? SECONDS : REPS;
      this.problem = weight.error
        ? `Weight: ${weight.error.toLowerCase()}.`
        : `${timed ? "Seconds" : "Reps"}: enter a number from ${min} to ${max}.`;
      return;
    }
    const set = {
      item: this.index,
      exercise: target.exercise,
      reps: timed ? null : count.value,
      seconds: timed ? count.value : null,
      weightKg: weight.value,
      doneAt: toRfc3339(new Date())
    };
    const id = await logSet({ ...this.#ref, ...set });
    this.sets = [...this.sets, { id, ...set }];
    row.setId = id;
    restTimer.start(target.rest_seconds);
  }

  async #undo(row: Row, set: LoggedSet) {
    const isLatest = this.sets.at(-1) === set;
    const isSame = set.exercise === this.item.target.exercise && (set.seconds !== null) === this.timed;
    await undoSet(set.id);
    row.weight = isSame ? (set.weightKg?.toString() ?? "") : null;
    row.count = isSame ? String(set.reps ?? set.seconds) : null;
    row.setId = null;
    this.sets = this.sets.filter(({ id }) => id !== set.id);
    if (isLatest) restTimer.skip();
  }
}
