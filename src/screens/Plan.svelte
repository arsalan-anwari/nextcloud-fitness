<script lang="ts">
  import { currentGoal } from "../lib/currentGoal.svelte";
  import { goalText } from "../lib/goal";
  import { nav } from "../lib/navigation/nav.svelte";
  import { planLength } from "../lib/plans/draft";
  import Badge from "../lib/ui/Badge.svelte";
  import Button from "../lib/ui/Button.svelte";
  import Card from "../lib/ui/Card.svelte";
  import ListRow from "../lib/ui/ListRow.svelte";
  import Screen from "../lib/ui/Screen.svelte";
  import { listPlans, type PlanOverview } from "../lib/workouts";
  import Goal from "./Goal.svelte";
  import Measurements from "./Measurements.svelte";
  import PlanBuilder from "./PlanBuilder.svelte";
  import PlanDetail from "./PlanDetail.svelte";

  let plans = $state.raw<PlanOverview[]>();
  let failed = $state(false);

  const open = (id: string) => nav.open(PlanDetail, { id });

  async function load() {
    try {
      plans = await listPlans();
      failed = false;
    } catch {
      failed = true;
    }
  }

  $effect(() => {
    if (nav.stack.length > 0) return;
    load();
    currentGoal.load();
  });
</script>

<Screen title="Plan">
  {#if failed}
    <p role="alert">Your plans could not be loaded.</p>
    <Button secondary onclick={load}>Try again</Button>
  {:else if plans}
    {#if plans.length}
      <ul class="flex flex-col gap-3">
        {#each plans as plan (plan.id)}
          <li>
            <Card>
              <ListRow onclick={() => open(plan.id)}>
                <span class="flex min-w-0 flex-1 flex-col">
                  <span class="font-semibold wrap-break-word">{plan.title}</span>
                  <span class="text-sm text-ink-muted">{planLength(plan.weeks, plan.daysPerWeek)}</span>
                </span>
                {#if plan.active}<Badge>Active</Badge>{/if}
              </ListRow>
            </Card>
          </li>
        {/each}
      </ul>
    {:else}
      <p class="text-ink-muted">No plans yet</p>
    {/if}
    <Button icon="plus" onclick={() => nav.openFullScreen(PlanBuilder, { onsaved: open })}>New plan</Button>
  {/if}
  <Card>
    <ListRow onclick={() => nav.open(Goal, {})}>
      <span class="font-semibold">{currentGoal.value === undefined ? "Goal" : goalText(currentGoal.value)}</span>
    </ListRow>
    <ListRow onclick={() => nav.open(Measurements, {})}>
      <span class="font-semibold">Measurements</span>
    </ListRow>
  </Card>
</Screen>
