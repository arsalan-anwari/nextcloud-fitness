<script lang="ts">
  import { untrack } from "svelte";
  import { nav } from "../lib/navigation/nav.svelte";
  import { byWeekday, sameDays, WEEKDAYS, workoutTitle } from "../lib/plans/week";
  import { plural } from "../lib/session.svelte";
  import Button from "../lib/ui/Button.svelte";
  import ConfirmDialog from "../lib/ui/ConfirmDialog.svelte";
  import Screen from "../lib/ui/Screen.svelte";
  import Switch from "../lib/ui/Switch.svelte";
  import { startPlan, type ActivePlan, type Plan } from "../lib/workouts";

  let { plan, running, onstarted }: { plan: Plan; /** Stops when this plan starts */ running: ActivePlan | null; onstarted: () => void } =
    $props();

  const first = $derived(plan.schedule[0].days.toSorted(byWeekday));
  const fixed = $derived(sameDays(plan) === null);
  const today = ((new Date().getDay() + 6) % 7) + 1;

  let chosen = $state(untrack(() => first.map(({ weekday }) => weekday)));
  let later = $state(false);
  let asking = $state(false);
  let busy = $state(false);
  let failed = $state(false);

  const again = $derived(running?.planId === plan.id);
  const left = $derived(chosen.some((weekday) => weekday >= today));
  const choosable = $derived(left && chosen.some((weekday) => weekday < today));
  const complete = $derived(chosen.length === first.length);

  function toggle(weekday: number) {
    chosen = chosen.includes(weekday)
      ? chosen.filter((day) => day !== weekday)
      : [...chosen, weekday].sort();
  }

  async function start() {
    if (busy) return;
    busy = true;
    failed = false;
    const stack = nav.stack;
    try {
      await startPlan(plan.id, fixed ? null : chosen.join(""), !left || (choosable && later));
      if (nav.stack === stack) nav.back();
      onstarted();
    } catch (error) {
      console.error(error);
      failed = true;
    }
    busy = false;
  }
</script>

<Screen title="Your training days" leave="back">
  <p class="text-ink-muted wrap-break-word">{plan.title}</p>
  <ul class="flex flex-col gap-2">
    {#each WEEKDAYS as name, index}
      {const place = $derived(chosen.indexOf(index + 1))}
      {const workout = $derived(first[place])}
      <li>
        <label
          class={[
            "flex min-h-14 items-center gap-4 rounded-control border bg-surface-raised px-4 py-2",
            place < 0 ? "border-transparent" : "border-accent"
          ]}
        >
          <input
            type="checkbox"
            class="size-6 shrink-0 accent-accent"
            checked={place >= 0}
            disabled={fixed || first.length === WEEKDAYS.length}
            onchange={() => toggle(index + 1)}
          />
          <span class="flex flex-1 flex-wrap justify-between gap-x-4">
            <span class="font-semibold">{name}</span>
            <span class="text-ink-muted">{workout ? workoutTitle(workout.letter) : place < 0 ? "Rest" : ""}</span>
          </span>
        </label>
      </li>
    {/each}
  </ul>
  {#if choosable}
    <Switch label="Start next Monday" bind:checked={later} />
  {/if}
  <p role="status" class="font-semibold empty:hidden">
    {complete ? "" : `Choose ${plural(first.length, "day")}`}
  </p>
  {#if failed}<p role="alert" class="font-semibold">The plan could not be started. Try again.</p>{/if}
  <Button icon="play" disabled={!complete || busy} onclick={() => (running ? (asking = true) : start())}>Start</Button>
</Screen>

<ConfirmDialog
  title={again ? "Start again?" : "Stop your current plan?"}
  confirm={again ? "Start again" : "Start this plan"}
  onconfirm={start}
  bind:open={asking}
>
  {#if running}
    <p>
      You have done {running.done} of {running.total} workouts of {running.title}. This ends that round.
    </p>
  {/if}
</ConfirmDialog>
