<script lang="ts">
  import { currentGoal } from "../lib/currentGoal.svelte";
  import { currentSync } from "../lib/currentSync.svelte";
  import { goalText } from "../lib/goal";
  import { Loaded } from "../lib/loaded.svelte";
  import { nav } from "../lib/navigation/nav.svelte";
  import { getLibrary } from "../lib/plans/catalog";
  import { planLength } from "../lib/plans/draft";
  import { hasUpdate } from "../lib/plans/library";
  import Badge from "../lib/ui/Badge.svelte";
  import Button from "../lib/ui/Button.svelte";
  import Card from "../lib/ui/Card.svelte";
  import ListRow from "../lib/ui/ListRow.svelte";
  import Screen from "../lib/ui/Screen.svelte";
  import { listPlans } from "../lib/workouts";
  import FindPlans from "./FindPlans.svelte";
  import Goal from "./Goal.svelte";
  import Measurements from "./Measurements.svelte";
  import PlanBuilder from "./PlanBuilder.svelte";
  import PlanDetail from "./PlanDetail.svelte";

  const plans = new Loaded(listPlans);
  const library = new Loaded(() => getLibrary(false));
  const updates = $derived(library.value?.plans.filter(hasUpdate).map(({ id }) => id) ?? []);

  const open = (id: string) => nav.open(PlanDetail, { id });

  $effect(() => {
    currentSync.workoutsVersion;
    if (nav.stack.length > 0) return;
    plans.load();
    library.load();
    currentGoal.load();
  });
</script>

<Screen title="Plan">
  {#if plans.failed}
    <p role="alert">Your plans could not be loaded.</p>
    <Button secondary onclick={plans.load}>Try again</Button>
  {:else if plans.value}
    {#if plans.value.length}
      <ul class="flex flex-col gap-3">
        {#each plans.value as plan (plan.id)}
          <li>
            <Card>
              <ListRow onclick={() => open(plan.id)}>
                <span class="flex min-w-0 flex-1 flex-wrap items-center gap-x-3 gap-y-1">
                  <span class="flex min-w-0 flex-1 basis-32 flex-col">
                    <span class="font-semibold wrap-break-word">{plan.title}</span>
                    <span class="text-sm text-ink-muted">{planLength(plan.weeks, plan.daysPerWeek)}</span>
                  </span>
                  <span class="flex flex-col items-end gap-1 empty:hidden">
                    {#if plan.active}<Badge filled>Active</Badge>{/if}
                    {#if updates.includes(plan.id)}<Badge>Update</Badge>{/if}
                  </span>
                </span>
              </ListRow>
            </Card>
          </li>
        {/each}
      </ul>
    {:else}
      <p class="text-ink-muted">No plans yet</p>
    {/if}
    <Button icon="search" onclick={() => nav.open(FindPlans, {})}>Find plans</Button>
    <Button secondary icon="plus" onclick={() => nav.openFullScreen(PlanBuilder, { onsaved: open })}>Create plan</Button>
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
