<script lang="ts">
  import { onMount, tick, untrack } from "svelte";
  import { MUSCLE_AREAS } from "../lib/body/muscles";
  import { currentSync } from "../lib/currentSync.svelte";
  import ExerciseDrawing from "../lib/exercises/ExerciseDrawing.svelte";
  import { exercises } from "../lib/exercises/exercises";
  import { Filters } from "../lib/exercises/filters.svelte";
  import LoadFailed from "../lib/LoadFailed.svelte";
  import { nav } from "../lib/navigation/nav.svelte";
  import PlanDrawing from "../lib/plans/PlanDrawing.svelte";
  import RestCard from "../lib/rest/RestCard.svelte";
  import { describeTarget, plural, Session } from "../lib/session.svelte";
  import Button from "../lib/ui/Button.svelte";
  import Card from "../lib/ui/Card.svelte";
  import Dialog from "../lib/ui/Dialog.svelte";
  import Icon from "../lib/ui/Icon.svelte";
  import IconButton from "../lib/ui/IconButton.svelte";
  import ProgressBar from "../lib/ui/ProgressBar.svelte";
  import Screen from "../lib/ui/Screen.svelte";
  import type { LoggedSet } from "../lib/workouts";
  import ExerciseDetail from "./ExerciseDetail.svelte";
  import ExercisePicker from "./ExercisePicker.svelte";

  let session = $state.raw<Session>();
  let failed = $state(false);
  let finishing = $state(false);
  let finishProblem = $state("");
  let saving = false;
  let top = $state<HTMLElement>();
  let screenLock: Promise<WakeLockSentinel> | undefined;

  onMount(() => {
    load();
    keepScreenOn();
    return () => screenLock?.then((lock) => lock.release()).catch(() => {});
  });

  // The system drops the lock whenever the app is hidden.
  function keepScreenOn() {
    if (document.visibilityState !== "visible") return;
    screenLock = navigator.wakeLock?.request("screen");
    screenLock?.catch(console.error);
  }

  $effect(() => {
    currentSync.workoutsVersion;
    untrack(() => session?.refresh());
  });

  async function load() {
    const version = currentSync.workoutsVersion;
    try {
      session = await Session.load();
      failed = false;
      if (version !== currentSync.workoutsVersion) session.refresh();
    } catch (error) {
      console.error(error);
      failed = true;
    }
  }

  async function openCurrent() {
    await load();
    await tick();
    top?.focus();
  }

  function go(session: Session, index: number) {
    session.go(index);
    top?.scrollIntoView();
  }

  function swap(session: Session, muscle = "") {
    const filters = new Filters();
    filters.area = MUSCLE_AREAS.get(muscle)?.[0] ?? "";
    const { exercise: old } = session.item.target;
    nav.open(ExercisePicker, {
      title: "Swap exercise",
      filters,
      onpick(exercise) {
        nav.back();
        if (session.item.target.exercise === old) session.change(exercise.id, false);
      }
    });
  }

  function openFinish() {
    finishProblem = "";
    finishing = true;
  }

  async function finish(session: Session) {
    if (saving) return;
    saving = true;
    finishProblem = "";
    const stack = nav.stack;
    try {
      await session.finish();
      if (nav.stack === stack) nav.back();
    } catch (error) {
      console.error(error);
      finishProblem = "The workout is not finished. Try again.";
    }
    saving = false;
  }

  function summary({ sets, rows, items }: Session) {
    const [first, last] = [sets[0], sets.at(-1)].map((set) => Date.parse(set?.doneAt ?? ""));
    const minutes = Math.round((last - first) / 60_000);
    const skipped = items.filter((item) => item.skipped).length;
    return [
      `${sets.length} of ${plural(rows.flat().length, "set")} done${minutes ? ` in ${minutes} min` : ""}.`,
      skipped ? `${plural(skipped, "exercise")} skipped.` : ""
    ].join(" ");
  }

  function countText(set: LoggedSet, timed: boolean) {
    if (set.seconds !== null) return timed ? set.seconds : `${set.seconds} s`;
    return timed ? `${set.reps} reps` : set.reps;
  }
</script>

<svelte:document onvisibilitychange={keepScreenOn} />

{#snippet finishButton()}
  <Button secondary icon="finish" class="px-4!" onclick={openFinish}>Finish</Button>
{/snippet}

<Screen
  title={session ? `Exercise ${session.index + 1} of ${session.items.length}` : "Workout"}
  leave="close"
  actions={session && finishButton}
>
  {#if failed}
    <LoadFailed what="workout" retry={load} />
  {:else if session}
    {const { index, item, timed, suggestion } = $derived(session)}
    {const { exercise: id, note } = $derived(item.target)}
    {const name = $derived(session.exerciseName(id))}
    {const shipped = $derived(exercises.find((exercise) => exercise.id === id))}
    {const planExercise = $derived(session.planExercise(id))}
    {const isLast = $derived(index === session.items.length - 1)}
    <div bind:this={top} tabindex="-1" class="scroll-mt-20 outline-none">
      <ProgressBar label="Exercises" value={index + 1} max={session.items.length} />
    </div>
    <div aria-live="polite">
      <h2 class="text-2xl font-bold">
        <button
          type="button"
          class="flex min-h-12 w-full flex-col gap-3 rounded-control text-left active:opacity-80"
          onclick={() => nav.open(ExerciseDetail, { id, planExercise, planId: session?.planId })}
        >
          <span aria-hidden="true" class="mx-auto empty:hidden">
            {#key id}
              {const size = $derived(session.rows[index].length > 3 ? "size-28" : "size-40")}
              {#if shipped}
                <ExerciseDrawing {id} {name} class={size} />
              {:else if planExercise}
                <PlanDrawing planId={session.planId} exercise={planExercise} class={size} />
              {/if}
            {/key}
          </span>
          <span class="flex w-full items-center justify-between gap-3">
            <span class="min-w-0 wrap-break-word">{name}</span>
            <Icon name="next" />
          </span>
        </button>
      </h2>
      <p class="text-ink-muted">{describeTarget(item.target, timed)}</p>
      {#if note}<p>{note}</p>{/if}
    </div>

    {#if item.skipped}
      <Card>
        <p class="font-semibold">Skipped</p>
        {#if !session.notice}
          <Button secondary icon="undo" onclick={() => session?.change(id, false)}>Undo skip</Button>
        {/if}
      </Card>
    {/if}
    {#if !item.skipped || session.rows[index].some((row) => row.setId)}
      <table class="w-full table-fixed text-center text-xl font-semibold tabular-nums">
        <thead class="text-base text-ink-muted">
          <tr>
            <th scope="col" class="w-10 font-normal">Set</th>
            <th scope="col" class="font-normal">kg</th>
            <th scope="col" class="font-normal">{timed ? "Seconds" : "Reps"}</th>
            <th scope="col" class="w-16 font-normal">Done</th>
          </tr>
        </thead>
        <tbody>
          {#each session.rows[index] as row, number}
            {const set = $derived(session.setOf(row))}
            {#if set || !item.skipped}
              <tr
                onfocusin={() => session && (session.editing = row)}
                onfocusout={() => session && (session.editing = null)}
              >
                <th scope="row">{number + 1}</th>
                {#if set}
                  <td>{set.weightKg ?? "–"}</td>
                  <td>
                    {countText(set, timed)}
                    {#if set.exercise !== id}
                      <span class="block text-sm font-normal">{session.exerciseName(set.exercise)}</span>
                    {/if}
                  </td>
                {:else}
                  <td class="p-1">
                    <input
                      class="field min-h-14 px-1 text-center"
                      type="text"
                      inputmode="decimal"
                      enterkeyhint="done"
                      autocomplete="off"
                      placeholder="–"
                      aria-label="Weight of set {number + 1} in kg"
                      value={row.weight ?? suggestion.weight}
                      oninput={(event) => (row.weight = event.currentTarget.value)}
                      onfocus={(event) => event.currentTarget.select()}
                    />
                  </td>
                  <td class="p-1">
                    <input
                      class="field min-h-14 px-1 text-center"
                      type="text"
                      inputmode="numeric"
                      enterkeyhint="done"
                      autocomplete="off"
                      aria-label="{timed ? 'Seconds' : 'Reps'} of set {number + 1}"
                      value={row.count ?? suggestion.count}
                      oninput={(event) => (row.count = event.currentTarget.value)}
                      onfocus={(event) => event.currentTarget.select()}
                    />
                  </td>
                {/if}
                <td class="py-1">
                  <button
                    type="button"
                    aria-label="Set {number + 1} done"
                    aria-pressed={!!set}
                    class={[
                      "mx-auto grid size-14 place-items-center rounded-control border-2 active:opacity-80",
                      set ? "border-accent bg-accent text-on-accent" : "border-ink-muted"
                    ]}
                    onclick={() => session?.toggle(row)}
                  >
                    {#if set}<Icon name="check" />{/if}
                  </button>
                </td>
              </tr>
            {/if}
          {/each}
        </tbody>
      </table>
    {/if}
    <p role="alert" class="font-semibold empty:hidden">{session.problem}</p>

    <RestCard />

    <div class="flex flex-wrap gap-2 *:flex-1 *:whitespace-nowrap">
      {#if !item.skipped && !session.notice}
        <Button secondary icon="skip" class="px-3!" aria-label="Skip exercise" onclick={() => session?.skip()}>Skip</Button>
        <Button
          secondary
          icon="swap"
          class="px-3!"
          aria-label="Swap exercise"
          onclick={() => session && swap(session, (shipped ?? planExercise)?.primary_muscle)}
        >
          Swap
        </Button>
        {#if item.swappedFrom}
          <Button
            secondary
            icon="undo"
            class="px-3!"
            onclick={() => item.swappedFrom && session?.change(item.swappedFrom, false)}
          >
            Undo swap
          </Button>
        {/if}
      {/if}
    </div>

    <div class="sticky bottom-0 -mb-4 flex flex-col gap-2 bg-surface py-2">
      <div role="status" class="flex flex-wrap items-center gap-2 empty:hidden">
        {#if session.notice}
          <p class="flex-1 basis-32 font-semibold">{session.notice.text}</p>
          <Button class="px-4!" onclick={session.notice.next ? openCurrent : () => nav.back()}>
            {session.notice.next ? "Current workout" : "Close"}
          </Button>
        {/if}
      </div>
      <div class="flex gap-2">
        <IconButton
          icon="back"
          label="Previous exercise"
          disabled={index === 0}
          onclick={() => session && go(session, index - 1)}
        />
        {#if isLast}
          <Button icon="finish" class="flex-1 px-2!" onclick={openFinish}>Finish</Button>
        {:else}
          <Button class="flex-1 px-2!" aria-label="Next exercise" onclick={() => session && go(session, index + 1)}>
            Next
            <Icon name="next" />
          </Button>
        {/if}
      </div>
    </div>

    <Dialog title="Finish {session.name}?" bind:open={finishing}>
      <p>{summary(session)}</p>
      {#if session.open.length}
        <div>
          <p class="font-semibold">Still open:</p>
          <ul class="list-disc pl-6">
            {#each session.open as { name, count }}<li>{name}, {plural(count, "set")}</li>{/each}
          </ul>
        </div>
      {/if}
      <p role="alert" class="font-semibold empty:hidden">{finishProblem}</p>
      <Button onclick={() => session && finish(session)}>
        {session.open.length ? "Finish anyway" : "Finish"}
      </Button>
      <Button secondary onclick={() => (finishing = false)}>Keep training</Button>
    </Dialog>
  {/if}
</Screen>
