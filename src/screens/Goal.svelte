<script lang="ts">
  import { onMount } from "svelte";
  import { currentGoal } from "../lib/currentGoal.svelte";
  import { formatDate, formatValue } from "../lib/format";
  import {
    deleteGoal,
    fastRate,
    RATE_LIMITS,
    reachTime,
    saveGoal,
    START_RATE,
    startTarget,
    targetLimits,
    type GoalKind
  } from "../lib/goal";
  import { history } from "../lib/history.svelte";
  import LoadFailed from "../lib/LoadFailed.svelte";
  import { nav } from "../lib/navigation/nav.svelte";
  import Button from "../lib/ui/Button.svelte";
  import { toDateTimeInput, toRfc3339 } from "../lib/ui/datetime";
  import DateTimeField from "../lib/ui/DateTimeField.svelte";
  import Dialog from "../lib/ui/Dialog.svelte";
  import NumberField from "../lib/ui/NumberField.svelte";
  import Screen from "../lib/ui/Screen.svelte";
  import SegmentedTabs from "../lib/ui/SegmentedTabs.svelte";
  import LogEntry from "./LogEntry.svelte";

  const KINDS = [
    { value: "cut", label: "Cut" },
    { value: "gain", label: "Gain" },
    { value: "maintain", label: "Maintain" }
  ];

  let now = $state(toDateTimeInput(new Date()));
  let chosenKind = $state<GoalKind | null>(null);
  let targets = $state<Partial<Record<GoalKind, number | null>>>({});
  let rates = $state<Partial<Record<GoalKind, number | null>>>({});
  let chosenStart = $state<string | null>(null);
  let problem = $state("");
  let saving = $state(false);
  let removing = $state(false);
  let removeProblem = $state("");

  const weights = $derived(history.entries?.weight ?? []);
  const last = $derived(weights.at(-1));
  const goal = $derived(currentGoal.value);
  const kind = $derived(chosenKind ?? goal?.kind ?? "cut");
  const old = $derived(goal?.kind === kind ? goal : null);
  const weight = $derived(last?.value ?? 0);
  const target = $derived(targets[kind] === undefined ? (old?.targetKg ?? startTarget(kind, weight)) : targets[kind]);
  const rate = $derived(rates[kind] === undefined ? (old?.weeklyRateKg ?? START_RATE[kind]) : rates[kind]);
  const start = $derived(
    chosenStart ?? (old && old.weeklyRateKg === rate ? toDateTimeInput(new Date(old.startedAt)) : now)
  );
  const fast = $derived(fastRate(kind, weight));
  const reach = $derived(
    target !== null && reachTime({ kind, targetKg: target, weeklyRateKg: rate }, weights, Date.now())
  );

  onMount(() => {
    history.load();
    currentGoal.load();
  });

  const updateNow = () => (now = toDateTimeInput(new Date()));

  async function finish(change: () => Promise<void>) {
    const stack = nav.stack;
    await change();
    await currentGoal.load();
    if (nav.stack === stack) nav.back();
  }

  async function save(event: SubmitEvent) {
    event.preventDefault();
    if (saving || target === null) return;
    saving = true;
    problem = "";
    try {
      const startedAt = toRfc3339(new Date(start));
      await finish(() => saveGoal({ kind, targetKg: target, weeklyRateKg: rate, startedAt }));
    } catch (error) {
      console.error(error);
      problem = "The goal could not be saved. Try again.";
    }
    saving = false;
  }

  async function remove() {
    try {
      await finish(deleteGoal);
    } catch (error) {
      console.error(error);
      removeProblem = "The goal could not be removed. Try again.";
    }
  }
</script>

<svelte:document onvisibilitychange={updateNow} />

<Screen title="Goal" leave="back">
  {#if history.failed}
    <LoadFailed what="measurements" retry={history.load} />
  {/if}
  {#if currentGoal.failed}
    <LoadFailed what="goal" retry={currentGoal.load} />
  {/if}
  {#if history.entries && goal !== undefined}
    {#if last}
      <form
        onsubmit={save}
        onfocusin={updateNow}
        class="flex flex-col gap-4"
      >
        <SegmentedTabs
          label="What is your goal?"
          items={KINDS}
          bind:value={() => kind, (value) => (chosenKind = value as GoalKind)}
        >
          <div class="flex flex-col gap-2">
            <p class="text-ink-muted">
              Your last weight is {formatValue("weight", weight)}, on {formatDate(last.time)}.
              Choose a target
              {#if kind === "maintain"}within 2% of it.{:else}{kind === "cut" ? "below" : "above"} it.{/if}
            </p>
            <NumberField
              label="Target weight (kg)"
              step={0.5}
              required
              {...targetLimits(kind, weight)}
              bind:value={() => target, (value) => (targets[kind] = value)}
            />
            {#if kind !== "maintain"}
              <NumberField
                label="{kind === 'cut' ? 'Loss' : 'Gain'} per week (kg)"
                step={0.05}
                decimals={2}
                required
                {...RATE_LIMITS}
                bind:value={() => rate, (value) => (rates[kind] = value)}
              />
            {/if}
            <p role="status" class="empty:hidden">
              {#if rate !== null && rate > fast}
                {#if kind === "cut"}
                  This is faster than the usual advice for losing weight: 0.5 to 1 kg a week.
                {:else}
                  This is faster than the usual advice for gaining: at your weight up to
                  {formatValue("weight", fast, { maximumFractionDigits: 2 })} a week.
                {/if}
              {/if}
            </p>
            {#if reach}
              <p>At this rate you reach your target around {formatDate(reach)}.</p>
            {/if}
          </div>
        </SegmentedTabs>
        <div>
          <DateTimeField
            label="Started on"
            max={now}
            bind:value={() => start, (value) => (chosenStart = value)}
          />
          <p class="pt-1 text-sm text-ink-muted">Only weights from this day on count for the check.</p>
        </div>
        <p role="alert" class="font-semibold empty:hidden">{problem}</p>
        <Button type="submit" disabled={saving}>Save</Button>
        {#if goal}
          <Button
            secondary
            onclick={() => {
              removeProblem = "";
              removing = true;
            }}>Remove goal</Button
          >
        {/if}
      </form>
    {:else}
      <p>Log your weight first. Your goal starts from there.</p>
      <Button onclick={() => nav.openFullScreen(LogEntry, {})}>Log weight</Button>
    {/if}
  {/if}
</Screen>

<Dialog title="Remove your goal?" bind:open={removing}>
  <p>Your measurements stay.</p>
  <p role="alert" class="font-semibold empty:hidden">{removeProblem}</p>
  <Button secondary onclick={() => (removing = false)}>Keep</Button>
  <Button onclick={remove}>Remove</Button>
</Dialog>
