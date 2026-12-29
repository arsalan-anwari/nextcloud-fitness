<script lang="ts">
  import { onMount } from "svelte";
  import { recentChange } from "../lib/chart";
  import { currentGoal } from "../lib/currentGoal.svelte";
  import { formatDate, formatValue } from "../lib/format";
  import { formatRate, goalText, judge, verdictText } from "../lib/goal";
  import { history } from "../lib/history.svelte";
  import LoadFailed from "../lib/LoadFailed.svelte";
  import MeasurementChart from "../lib/MeasurementChart.svelte";
  import type { Metric } from "../lib/measurements";
  import { nav } from "../lib/navigation/nav.svelte";
  import Button from "../lib/ui/Button.svelte";
  import Card from "../lib/ui/Card.svelte";
  import Icon from "../lib/ui/Icon.svelte";
  import ListRow from "../lib/ui/ListRow.svelte";
  import ProgressBar from "../lib/ui/ProgressBar.svelte";
  import Screen from "../lib/ui/Screen.svelte";
  import StatTile from "../lib/ui/StatTile.svelte";
  import { getActivePlan, type ActivePlan } from "../lib/workouts";
  import ActiveWorkout from "./ActiveWorkout.svelte";
  import Goal from "./Goal.svelte";
  import LogEntry from "./LogEntry.svelte";
  import Measurements from "./Measurements.svelte";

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
    if (!goal || !check || check.change === null) return shown;
    const target = { cut: -1, gain: 1, maintain: 0 }[goal.kind] * (goal.weeklyRateKg ?? 0);
    const note = `${formatValue("weight", check.change, { signDisplay: "exceptZero" })} a week`;
    return { ...shown, note: target ? `${note}, target ${formatRate(target)}` : note };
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
      <StatTile {...weightTile()} />
      <StatTile {...tile("waist", "Waist")} />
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
    <Card>
      <h2 class="font-semibold">
        <ListRow onclick={() => nav.open(Measurements, {})}>Weight, last 3 months</ListRow>
      </h2>
      <MeasurementChart metric="weight" entries={weights} range="quarter" />
      {#if goal === null}
        <ListRow onclick={openGoal}><span class="font-semibold">{goalText(goal)}</span></ListRow>
      {/if}
    </Card>
  {:else if entries}
    <Card>
      <h2 class="text-xl font-bold">No measurements yet</h2>
      <p>Log your weight today. After a few days you can see how it changes.</p>
    </Card>
  {/if}
  <Button onclick={() => nav.openFullScreen(LogEntry, {})}>Log weight</Button>
</Screen>
