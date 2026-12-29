<script lang="ts">
  import { onMount } from "svelte";
  import { recentChange } from "../lib/chart";
  import { currentGoal } from "../lib/currentGoal.svelte";
  import { formatDate, formatValue } from "../lib/format";
  import { currentSync } from "../lib/currentSync.svelte";
  import { goalText, judge, verdictText } from "../lib/goal";
  import { history } from "../lib/history.svelte";
  import LoadFailed from "../lib/LoadFailed.svelte";
  import MeasurementChart from "../lib/MeasurementChart.svelte";
  import type { Metric } from "../lib/measurements";
  import { nav } from "../lib/navigation/nav.svelte";
  import Button from "../lib/ui/Button.svelte";
  import Card from "../lib/ui/Card.svelte";
  import Icon from "../lib/ui/Icon.svelte";
  import IconButton from "../lib/ui/IconButton.svelte";
  import ListRow from "../lib/ui/ListRow.svelte";
  import ProgressBar from "../lib/ui/ProgressBar.svelte";
  import Screen from "../lib/ui/Screen.svelte";
  import StatTile from "../lib/ui/StatTile.svelte";
  import { getActivePlan, type ActivePlan } from "../lib/workouts";
  import ActiveWorkout from "./ActiveWorkout.svelte";
  import Goal from "./Goal.svelte";
  import LogEntry from "./LogEntry.svelte";
  import Measurements from "./Measurements.svelte";
  import Settings from "./Settings.svelte";

  let plan = $state.raw<ActivePlan | null>();
  let planFailed = $state(false);

  const entries = $derived(history.entries);
  const hasEntries = $derived(entries !== null && Object.keys(entries).length > 0);

  const goal = $derived(currentGoal.value);
  const weights = $derived(entries?.weight ?? []);
  const check = $derived(goal && judge(goal, weights, Date.now()));
  const verdict = $derived(goal && check && verdictText(goal, check.verdict, weights, Date.now()));

  onMount(() => {
    history.load();
    currentGoal.load();
  });

  $effect(() => {
    if (nav.stack.length === 0) loadPlan();
  });

  async function loadPlan() {
    try {
      plan = await getActivePlan();
      planFailed = false;
    } catch (error) {
      console.error(error);
      planFailed = true;
    }
  }

  const openGoal = () => nav.open(Goal, {});

  function weightTile() {
    const shown = tile("weight", "Weight");
    if (!shown || typeof check?.change !== "number") return shown;
    return { ...shown, note: `${formatValue("weight", check.change, { signDisplay: "exceptZero" })} a week` };
  }

  function tile(metric: Metric, label: string) {
    const points = entries?.[metric] ?? [];
    const last = points.at(-1);
    if (!last) return null;
    const recent = recentChange(points, Date.now());
    const change = recent && formatValue(metric, recent.change, { signDisplay: "exceptZero" });
    const note = recent?.change ? `${change} in a ${recent.period}` : `Same as a ${recent?.period} ago`;
    return {
      label,
      value: formatValue(metric, last.value),
      note: recent ? note : formatDate(last.time)
    };
  }
</script>

{#snippet logButton()}
  <Button icon="plus" onclick={() => nav.openFullScreen(LogEntry, {})}>Log weight</Button>
{/snippet}

{#snippet weightCard()}
  <Card>
    <h2 class="font-semibold">
      <ListRow onclick={() => nav.open(Measurements, {})}>Weight</ListRow>
    </h2>
    <MeasurementChart metric="weight" entries={weights} range="quarter" />
    {#if hasEntries && goal === null}
      <ListRow onclick={openGoal}><span class="font-semibold">{goalText(goal)}</span></ListRow>
    {/if}
  </Card>
{/snippet}

<Screen title="Home">
  {#snippet actions()}
    <span class="relative">
      <IconButton
        icon="settings"
        label={currentSync.needsUser ? "Settings, syncing stopped" : "Settings"}
        onclick={() => nav.open(Settings, {})}
      />
      {#if currentSync.needsUser}
        <span aria-hidden="true" class="pointer-events-none absolute top-2 right-2 size-3 rounded-full bg-accent"></span>
      {/if}
    </span>
  {/snippet}
  {#if planFailed}
    <LoadFailed what="plan" retry={loadPlan} />
  {:else if plan}
    <Card>
      <div>
        <p class="text-sm text-ink-muted wrap-break-word">
          {plan.title}{#if plan.workout}, week {plan.workout.week} of {plan.weeks}{/if}
        </p>
        <h2 class="text-xl font-bold wrap-break-word">{plan.workout?.name ?? "Plan finished"}</h2>
      </div>
      <div class="flex items-center gap-3">
        <div class="flex-1"><ProgressBar label="Workouts done" value={plan.done} max={plan.total} /></div>
        <span aria-hidden="true" class="text-sm text-ink-muted tabular-nums">{plan.done} / {plan.total}</span>
      </div>
      {#if plan.workout}
        <Button icon="play" onclick={() => nav.openFullScreen(ActiveWorkout, {})}>
          {plan.workout.sets.length ? "Continue" : "Start"}
        </Button>
      {/if}
    </Card>
  {:else if plan === null}
    <Card>
      <h2 class="text-xl font-bold">No active plan</h2>
      <Button secondary icon="plan" onclick={() => nav.select("plan")}>Choose a plan</Button>
    </Card>
  {/if}

  {#if history.failed}
    <LoadFailed what="measurements" retry={history.load} />
  {/if}
  {#if entries && !hasEntries && !history.failed}
    {@render logButton()}
    {@render weightCard()}
  {/if}
  {#if hasEntries}
    <div class="flex gap-4">
      {#each [weightTile(), tile("waist", "Waist")] as shown}
        {#if shown}<StatTile {...shown} />{/if}
      {/each}
    </div>
    {#if currentGoal.failed}
      <LoadFailed what="goal" retry={currentGoal.load} />
    {:else if goal && check && verdict}
      <Card>
        <ListRow onclick={openGoal}>
          <span class="flex flex-col gap-1">
            <span class="text-ink-muted">{goalText(goal)}</span>
            <span class="flex items-center gap-2 text-xl font-bold">
              {#if check.verdict === "on-track" || check.verdict === "reached"}<Icon name="check" />{/if}
              {verdict.title}
            </span>
            {#if verdict.detail}<span class="text-sm text-ink-muted">{verdict.detail}</span>{/if}
          </span>
        </ListRow>
      </Card>
    {/if}
    {@render weightCard()}
  {/if}
  {#if hasEntries || !entries || history.failed}{@render logButton()}{/if}
</Screen>
