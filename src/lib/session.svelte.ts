import { capitalize, exercises } from "./exercises/exercises";
import { isTimed, planWeeks } from "./plans/draft";
import { workoutTitle } from "./plans/week";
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
  type ActivePlan,
  type LoggedSet,
  type Plan,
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

const plannedExercise = ({ target, swappedFrom }: WorkoutItem) => swappedFrom ?? target.exercise;

export class Session {
  readonly name: string;
  index = $state(0);
  problem = $state("");
  items = $state.raw<WorkoutItem[]>([]);
  /** In the order they were done */
  sets = $state.raw<LoggedSet[]>([]);
  rows = $state<Row[][]>([]);
  /** Set when this is not the current workout any more. Sets are still saved then. */
  notice = $state.raw<{ text: string; next: boolean } | null>(null);
  /** The row with the cursor in it */
  editing: Row | null = null;
  #changing = false;
  #finished = false;
  #writing = 0;
  #writes = 0;
  #loads = 0;
  /** Something changed on another phone during a write */
  #stale = false;
  #ref;
  #planExercises;

  constructor(roundId: string, workout: Workout, planExercises: PlanExercise[] = [], readonly planId = "") {
    this.name = workoutTitle(workout.letter);
    this.#merge(workout);
    this.index = resumeAt(workout.items, workout.sets);
    this.#ref = { roundId, week: workout.week, day: workout.day };
    this.#planExercises = planExercises;
  }

  static async load() {
    const active = await getActivePlan();
    if (!active?.workout) throw new Error("there is no workout to do");
    const plan = await getPlan(active.planId);
    return new Session(active.roundId, active.workout, plan.exercises, active.planId);
  }

  /** Shows what changed on another phone. The exercise on the screen and what the user typed stay. */
  async refresh() {
    if (this.#finished) return;
    this.#stale = this.#writing > 0;
    if (this.#stale) return;
    const load = ++this.#loads;
    const writes = this.#writes;
    try {
      const active = await getActivePlan();
      const plan = active?.roundId === this.#ref.roundId ? await getPlan(active.planId) : null;
      if (load !== this.#loads || this.#finished) return;
      if (writes !== this.#writes) await this.refresh();
      else this.#show(active, plan);
    } catch (error) {
      console.error(error);
    }
  }

  get item() {
    return this.items[this.index];
  }

  get timed() {
    const { target, swappedFrom } = this.item;
    if (!swappedFrom) return target.seconds !== undefined;
    const last = this.#lastSet(this.item);
    if (last) return last.seconds !== null;
    const exercise = exercises.find(({ id }) => id === target.exercise);
    return exercise ? isTimed(exercise) : target.seconds !== undefined;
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
      await this.#write(() => (set ? this.#undo(row, set) : this.#log(row)));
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
      await this.#write(async () => {
        const item = await changeItem({ ...this.#ref, item: index, exercise, skipped });
        this.items = this.items.with(index, item);
        if (swapped) {
          for (const row of this.rows[index]) row.weight = row.count = null;
        }
      });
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
    this.#finished = true;
    restTimer.skip();
  }

  async #write(action: () => Promise<void>) {
    this.#writing++;
    this.#writes++;
    try {
      await action();
    } finally {
      this.#writing--;
      // A set can make this the current workout again.
      if (!this.#writing && (this.#stale || this.notice)) this.refresh();
    }
  }

  #show(active: ActivePlan | null, plan: Plan | null) {
    const { week, day } = this.#ref;
    const workout = active?.workout;
    if (plan && workout?.week === week && workout.day === day) {
      const name = this.exerciseName(plannedExercise(this.item));
      this.notice = null;
      this.#planExercises = plan.exercises ?? [];
      if (this.#merge(workout)) return;
      this.go(resumeAt(workout.items, workout.sets));
      this.problem = `${name} is no longer in your plan.`;
      return;
    }
    const finished = plan && active?.finished.some((place) => place[0] === week && place[1] === day);
    if (plan && !finished && planWeeks(plan)[week - 1]?.days[day - 1]) {
      this.notice = null;
      return;
    }
    this.notice = {
      text: finished
        ? "Finished on your other phone"
        : plan
          ? "Your plan has changed"
          : "Stopped on your other phone",
      next: !!workout && (workout.busy || workout.inDays === 0)
    };
  }

  /** False when the exercise on the screen is gone */
  #merge({ items, sets }: Workout) {
    const old = this.items;
    for (const row of this.rows[this.index] ?? []) {
      if (row.setId || (row.weight === null && row.count === null && row !== this.editing)) continue;
      // The suggestion can change now, but not in a row the user is filling in.
      row.weight ??= this.suggestion.weight;
      row.count ??= this.suggestion.count;
    }
    const kept = (index: number) =>
      index < old.length && index < items.length && plannedExercise(old[index]) === plannedExercise(items[index]);
    const moved = old.flatMap((item, index) => (kept(index) ? [] : [{ exercise: plannedExercise(item), index }]));
    const from = items.map((item, index) => {
      if (kept(index)) return index;
      const found = moved.findIndex(({ exercise }) => exercise === plannedExercise(item));
      return found < 0 ? -1 : moved.splice(found, 1)[0].index;
    });
    this.rows = items.map(({ target }, index) => {
      const rows = this.rows[from[index]] ?? [];
      if (old[from[index]]?.target.exercise !== target.exercise) {
        for (const row of rows) row.weight = row.count = null;
      }
      const ids = sets.filter((set) => set.item === index).map((set) => set.id);
      this.#fill(rows, ids, target.sets);
      return rows;
    });
    this.items = items;
    this.sets = sets;
    const shown = from.indexOf(this.index);
    if (shown >= 0) this.index = shown;
    return shown >= 0;
  }

  #fill(rows: Row[], ids: string[], count: number) {
    const add = (setId: string | null) => rows.push({ setId, weight: null, count: null, busy: false });
    const untouched = (row: Row) =>
      !row.setId && row.weight === null && row.count === null && row !== this.editing;
    for (const row of rows) {
      if (row.setId && !ids.includes(row.setId)) row.setId = null;
    }
    for (const id of ids) {
      if (rows.some((row) => row.setId === id)) continue;
      const row = rows.find(untouched);
      if (row) row.setId = id;
      else add(id);
    }
    while (rows.length < count) add(null);
    while (rows.length > Math.max(count, ids.length)) {
      const spare = rows.findLastIndex(untouched);
      if (spare < 0) break;
      rows.splice(spare, 1);
    }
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
