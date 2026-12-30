<script lang="ts">
  import { tick, untrack } from "svelte";
  import { Filters } from "../lib/exercises/filters.svelte";
  import { nav } from "../lib/navigation/nav.svelte";
  import {
    copyWeek,
    emptyPlan,
    exerciseName,
    findProblems,
    itemProblem,
    MAX_DAY_NAME,
    MAX_TITLE,
    MAX_WEEKS,
    move,
    newItem,
    newWeek,
    newWorkout,
    nextLetter,
    planDay,
    removeWorkout,
    summarize,
    toDraft,
    toItem,
    toPlan,
    type DraftItem,
    type DraftWeek,
    type DraftWorkout
  } from "../lib/plans/draft";
  import { byWeekday, WEEKDAYS, weekdayName, workoutTitle } from "../lib/plans/week";
  import WeekStrip from "../lib/plans/WeekStrip.svelte";
  import ItemEditor from "../lib/plans/ItemEditor.svelte";
  import Button from "../lib/ui/Button.svelte";
  import Card from "../lib/ui/Card.svelte";
  import ConfirmDialog from "../lib/ui/ConfirmDialog.svelte";
  import Dialog from "../lib/ui/Dialog.svelte";
  import IconButton from "../lib/ui/IconButton.svelte";
  import Screen from "../lib/ui/Screen.svelte";
  import SegmentedTabs from "../lib/ui/SegmentedTabs.svelte";
  import { savePlan, type Plan } from "../lib/workouts";
  import ExercisePicker from "./ExercisePicker.svelte";

  let { plan, active = false, onsaved }: { plan?: Plan; active?: boolean; onsaved?: (id: string) => void } =
    $props();

  const depth = nav.stack.length;
  const original = untrack(() => plan) ?? emptyPlan;
  const filters = new Filters();
  const draft = $state(toDraft(original));
  const written = () => JSON.stringify(toPlan(original, draft));
  const before = written();

  let week = $state("0");
  let editing = $state<{ workout: DraftWorkout; item: DraftItem } | null>(null);
  let picking = $state<number | null>(null);
  let removing = $state.raw<{ name: string; remove: () => void } | null>(null);
  let leaving = $state(false);
  let saving = $state(false);
  let checked = $state(false);
  let failed = $state(false);
  let status = $state("");
  let weekTabs: HTMLElement;

  const shown = $derived(draft.weeks[Number(week)]);
  const problems = $derived(checked ? findProblems(draft) : []);
  const problemAt = (target: string) => problems.find((problem) => problem.target === target)?.message;
  const nameOf = (item: DraftItem) => exerciseName(item.exercise, original.exercises);

  async function focus(id: string) {
    await tick();
    document.getElementById(id)?.focus();
  }

  async function showWeek(index: number) {
    week = String(index);
    await tick();
    weekTabs.querySelector("[role=tab][data-state=active]")?.scrollIntoView({ block: "nearest", inline: "nearest" });
  }

  function addWeek(added: DraftWeek) {
    draft.weeks.push(added);
    showWeek(draft.weeks.length - 1);
    status = `Week ${draft.weeks.length} added`;
  }

  function removeWeek(index: number) {
    draft.weeks.splice(index, 1);
    showWeek(Math.min(index, draft.weeks.length - 1));
    status = `Week ${index + 1} removed`;
  }

  function addWorkout() {
    const added = newWorkout(nextLetter(shown));
    shown.workouts.push(added);
    status = `${workoutTitle(added.letter)} added`;
    focus(added.key);
  }

  function remove(workout: DraftWorkout) {
    removeWorkout(shown, workout);
    status = `${workoutTitle(workout.letter)} removed`;
    focus(shown.workouts[0].key);
  }

  function pick(weekday: number, letter: string | null) {
    planDay(shown, weekday, letter);
    picking = null;
  }

  function daysOf({ letter }: DraftWorkout) {
    const days = shown.days.filter((day) => day.letter === letter).sort(byWeekday);
    return days.map(({ weekday }) => weekdayName(weekday)).join(", ") || "Not on a day yet";
  }

  function confirmRemoval(name: string, workouts: DraftWorkout[], remove: () => void) {
    if (active || workouts.some(({ items }) => items.length)) removing = { name, remove };
    else remove();
  }

  function addExercise(workout: DraftWorkout) {
    filters.search = "";
    nav.open(ExercisePicker, {
      filters,
      onpick(exercise) {
        workout.items.push(newItem(exercise));
        status = `${exercise.name} added`;
        nav.back();
      }
    });
  }

  function removeExercise({ workout, item }: { workout: DraftWorkout; item: DraftItem }) {
    editing = null;
    workout.items.splice(workout.items.indexOf(item), 1);
    status = `${nameOf(item)} removed`;
    focus(`${workout.key}-add`);
  }

  async function moveExercise(event: Event & { currentTarget: HTMLElement }, { items }: DraftWorkout, from: number, to: number) {
    const button = event.currentTarget;
    status = `${nameOf(items[from])} is now number ${to + 1} of ${items.length}`;
    move(items, from, to);
    await tick();
    const usable = button.matches(":disabled") ? button.parentElement?.querySelector("button:enabled") : button;
    (usable as HTMLElement | null)?.focus();
  }

  async function save() {
    checked = true;
    failed = false;
    const [problem] = findProblems(draft);
    if (problem) {
      if (problem.week !== undefined) await showWeek(problem.week);
      return focus(problem.target);
    }
    saving = true;
    try {
      const id = await savePlan(toPlan(original, draft));
      nav.back();
      onsaved?.(id);
    } catch {
      failed = true;
    }
    saving = false;
  }

  function leave() {
    if (saving) return;
    if (written() === before) nav.back();
    else leaving = true;
  }

  // The Android back button arrives as Escape, and cancelling it keeps this screen open.
  function keepOpen(event: KeyboardEvent) {
    if (event.key !== "Escape" || event.defaultPrevented || nav.stack.length !== depth) return;
    if (editing || picking || removing || leaving || (!saving && written() === before)) return;
    event.preventDefault();
    leave();
  }
</script>

<svelte:document onkeydown={keepOpen} />

{#snippet problem(target: string)}
  <p id="{target}-problem" class="text-sm font-semibold empty:hidden">{problemAt(target)}</p>
{/snippet}

<Screen title={draft.title.trim() || "New plan"} leave="back" onleave={leave}>
  {#snippet actions()}
    <Button icon="check" class="px-4!" disabled={saving} onclick={save}>Save</Button>
  {/snippet}

  {#if failed}<p role="alert" class="font-semibold">Your plan could not be saved. Try again.</p>{/if}
  <div class="flex flex-col gap-1">
    <input
      id="plan-name"
      type="text"
      aria-label="Plan name"
      placeholder="Plan name"
      autocomplete="off"
      maxlength={MAX_TITLE}
      bind:value={draft.title}
      aria-required="true"
      aria-invalid={!!problemAt("plan-name")}
      aria-describedby="plan-name-problem"
      class="field"
    />
    {@render problem("plan-name")}
  </div>

  <div bind:this={weekTabs}>
    <SegmentedTabs
      label="Weeks"
      items={draft.weeks.map((_, index) => ({ value: String(index), label: `Week ${index + 1}` }))}
      bind:value={week}
    >
      <div class="flex flex-col gap-6">
        <div class="flex flex-wrap gap-2 text-sm *:flex-1 *:whitespace-nowrap">
          <Button
            secondary
            icon="copy"
            class="px-1!"
            aria-label="Copy week"
            disabled={draft.weeks.length >= MAX_WEEKS}
            onclick={() => addWeek(copyWeek(shown))}
          >
            Copy
          </Button>
          <Button
            secondary
            icon="plus"
            class="px-1!"
            aria-label="Add week"
            disabled={draft.weeks.length >= MAX_WEEKS}
            onclick={() => addWeek(newWeek())}
          >
            Add
          </Button>
          <Button
            secondary
            icon="delete"
            class="px-1!"
            aria-label="Remove week"
            disabled={draft.weeks.length === 1}
            onclick={() => confirmRemoval(`week ${Number(week) + 1}`, shown.workouts, () => removeWeek(Number(week)))}
          >
            Remove
          </Button>
        </div>
        <div id="{shown.key}-days" tabindex="-1" class="flex scroll-mt-20 flex-col gap-2 outline-none">
          <p class="text-sm text-ink-muted">Tap a day to choose its workout</p>
          <WeekStrip days={shown.days} onpick={(weekday) => (picking = weekday)} />
          {@render problem(`${shown.key}-days`)}
        </div>
        {#each shown.workouts as workout (workout.key)}
          {const title = $derived(workoutTitle(workout.letter))}
          <section aria-labelledby={workout.key} class="flex flex-col gap-3">
            <div class="flex items-center gap-1">
              <div class="flex-1">
                <h2 id={workout.key} tabindex="-1" class="scroll-mt-20 text-lg font-bold outline-none">{title}</h2>
                <p class="text-sm text-ink-muted">{daysOf(workout)}</p>
              </div>
              <IconButton
                icon="delete"
                label="Remove {title}"
                disabled={shown.workouts.length === 1}
                onclick={() => confirmRemoval(title, [workout], () => remove(workout))}
              />
            </div>
            <input
              type="text"
              autocomplete="off"
              aria-label="Name of {title}"
              placeholder="Name, such as Push"
              maxlength={MAX_DAY_NAME}
              bind:value={workout.name}
              class="field"
            />
            {#if workout.items.length}
              <ul class="flex flex-col gap-3">
                {#each workout.items as item, index (item.key)}
                  {const wrong = $derived(itemProblem(item))}
                  <li>
                    <Card>
                      <div class="flex items-center gap-1">
                        <button
                          id={item.key}
                          type="button"
                          onclick={() => (editing = { workout, item })}
                          class="flex min-h-12 min-w-0 flex-1 flex-col justify-center rounded-control text-left active:opacity-80"
                        >
                          <span class="font-semibold wrap-break-word">
                            <span class="sr-only">Edit</span>
                            {nameOf(item)}
                          </span>
                          <span class={["text-sm underline underline-offset-4", wrong ? "font-semibold" : "text-ink-muted"]}>
                            {wrong || summarize(toItem(item))}
                          </span>
                        </button>
                        <div class="flex">
                          <IconButton
                            icon="up"
                            label="Move {nameOf(item)} up"
                            disabled={index === 0}
                            onclick={(event) => moveExercise(event, workout, index, index - 1)}
                          />
                          <IconButton
                            icon="down"
                            label="Move {nameOf(item)} down"
                            disabled={index === workout.items.length - 1}
                            onclick={(event) => moveExercise(event, workout, index, index + 1)}
                          />
                        </div>
                      </div>
                    </Card>
                  </li>
                {/each}
              </ul>
            {/if}
            <Button
              secondary
              icon="plus"
              id="{workout.key}-add"
              aria-describedby="{workout.key}-add-problem"
              onclick={() => addExercise(workout)}
            >
              Add exercise
            </Button>
            {@render problem(`${workout.key}-add`)}
          </section>
        {/each}
        <Button secondary icon="plus" disabled={shown.workouts.length >= WEEKDAYS.length} onclick={addWorkout}>
          Add workout {nextLetter(shown)}
        </Button>
      </div>
    </SegmentedTabs>
  </div>
  <p role="status" class="sr-only">{status}</p>
</Screen>

<Dialog
  title={editing ? nameOf(editing.item) : ""}
  bind:open={() => editing !== null, (open) => { if (!open) editing = null; }}
>
  {#if editing}
    {const edited = untrack(() => editing!)}
    <ItemEditor bind:item={edited.item} ondone={() => (editing = null)} onremove={() => removeExercise(edited)} />
  {/if}
</Dialog>

<Dialog
  title={weekdayName(picking ?? 1)}
  bind:open={() => picking !== null, (open) => { if (!open) picking = null; }}
>
  {#if picking !== null}
    {const weekday = $derived(picking)}
    {const now = $derived(shown.days.find((day) => day.weekday === weekday)?.letter ?? null)}
    {#each [...shown.workouts.map(({ letter }) => letter), null] as letter}
      <Button secondary={letter !== now} aria-pressed={letter === now} onclick={() => pick(weekday, letter)}>
        {letter ? workoutTitle(letter) : "Rest"}
      </Button>
    {/each}
    {#if active && now}
      <p class="text-sm text-ink-muted">If you already did it, Rest makes the next one count as done.</p>
    {/if}
  {/if}
</Dialog>

<ConfirmDialog
  title="Remove {removing?.name}?"
  confirm="Remove"
  onconfirm={() => removing?.remove()}
  bind:open={() => removing !== null, (open) => { if (!open) removing = null; }}
>
  <p>
    Its exercises are removed too.
    {#if active}If you already did it, the next one counts as done.{/if}
  </p>
</ConfirmDialog>

<ConfirmDialog
  title="Leave without saving?"
  confirm="Discard changes"
  cancel="Keep editing"
  onconfirm={() => nav.back()}
  bind:open={leaving}
>
  <p>Your changes to this plan are not saved yet.</p>
</ConfirmDialog>
