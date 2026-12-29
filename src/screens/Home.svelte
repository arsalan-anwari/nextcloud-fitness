<script lang="ts">
  import { onMount } from "svelte";
  import { recentChange } from "../lib/chart";
  import { formatDate, formatValue } from "../lib/format";
  import { history } from "../lib/history.svelte";
  import LoadFailed from "../lib/LoadFailed.svelte";
  import MeasurementChart from "../lib/MeasurementChart.svelte";
  import type { Metric } from "../lib/measurements";
  import { nav } from "../lib/navigation/nav.svelte";
  import Button from "../lib/ui/Button.svelte";
  import Card from "../lib/ui/Card.svelte";
  import ListRow from "../lib/ui/ListRow.svelte";
  import ProgressBar from "../lib/ui/ProgressBar.svelte";
  import Screen from "../lib/ui/Screen.svelte";
  import StatTile from "../lib/ui/StatTile.svelte";
  import { getActivePlan, type ActivePlan } from "../lib/workouts";
  import ActiveWorkout from "./ActiveWorkout.svelte";
  import LogEntry from "./LogEntry.svelte";
  import Measurements from "./Measurements.svelte";

  let plan = $state.raw<ActivePlan | null>();
  let planFailed = $state(false);

  const entries = $derived(history.entries);
  const hasEntries = $derived(entries !== null && Object.keys(entries).length > 0);

  onMount(history.load);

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

  function tile(metric: Metric, label: string) {
    const points = entries?.[metric] ?? [];
    const last = points.at(-1);
    if (!last) return { label, value: "–", note: "No entries yet" };
    const recent = recentChange(points, Date.now());
    const change = recent && formatValue(metric, recent.change, { signDisplay: "exceptZero" });
    const note = recent?.change ? `${change} in a ${recent.period}` : `Same as a ${recent?.period} ago`;
    return {
      label,
      value: formatValue(metric, last.value),
      note: recent ? note : `On ${formatDate(last.time)}`
    };
  }
</script>

<Screen title="Home">
  {#if planFailed}
    <LoadFailed what="plan" retry={loadPlan} />
  {:else if plan}
    <Card>
      <div>
        <h2 class="text-xl font-bold wrap-break-word">
          {plan.title}{#if plan.workout}, week {plan.workout.week} of {plan.weeks}{/if}
        </h2>
        <p>{plan.workout ? `Today: ${plan.workout.name}` : "You finished this plan."}</p>
      </div>
      <ProgressBar label="Workouts done" value={plan.done} max={plan.total} />
      <p class="text-sm text-ink-muted">{plan.done} of {plan.total} workouts done</p>
      {#if plan.workout}
        <Button onclick={() => nav.openFullScreen(ActiveWorkout, {})}>
          {plan.workout.sets.length ? "Continue" : "Start"} workout
        </Button>
      {/if}
    </Card>
  {:else if plan === null}
    <Card>
      <h2 class="text-xl font-bold">No active plan</h2>
      <p>Start a plan to see your next workout and your progress here.</p>
      <Button secondary onclick={() => nav.select("plan")}>Go to Plan</Button>
    </Card>
  {/if}

  {#if history.failed}
    <LoadFailed what="measurements" retry={history.load} />
  {/if}
  {#if hasEntries}
    <div class="flex gap-4">
      <StatTile {...tile("weight", "Weight")} />
      <StatTile {...tile("waist", "Waist")} />
    </div>
    <Card>
      <h2 class="font-semibold">
        <ListRow onclick={() => nav.open(Measurements, {})}>Weight, last 3 months</ListRow>
      </h2>
      <MeasurementChart metric="weight" entries={entries?.weight ?? []} range="quarter" />
    </Card>
  {:else if entries}
    <Card>
      <h2 class="text-xl font-bold">No measurements yet</h2>
      <p>Log your weight today. After a few days you can see how it changes.</p>
    </Card>
  {/if}
  <Button onclick={() => nav.openFullScreen(LogEntry, {})}>Log weight</Button>
</Screen>
