<script lang="ts">
  import { tick } from "svelte";
  import { nav } from "../lib/navigation/nav.svelte";
  import { copyTitle, exerciseName, planLength, planWeeks, summarize } from "../lib/plans/draft";
  import Badge from "../lib/ui/Badge.svelte";
  import Button from "../lib/ui/Button.svelte";
  import Card from "../lib/ui/Card.svelte";
  import ConfirmDialog from "../lib/ui/ConfirmDialog.svelte";
  import Screen from "../lib/ui/Screen.svelte";
  import SegmentedTabs from "../lib/ui/SegmentedTabs.svelte";
  import {
    deletePlan,
    getActivePlan,
    getPlan,
    savePlan,
    startPlan,
    type ActivePlan,
    type Plan
  } from "../lib/workouts";
  import PlanBuilder from "./PlanBuilder.svelte";

  let { id }: { id: string } = $props();

  const depth = nav.stack.length;
  let plan = $state.raw<Plan>();
  let current = $state.raw<ActivePlan | null>(null);
  let week = $state("0");
  let starting = $state(false);
  let deleting = $state(false);
  let busy = $state(false);
  let status = $state("");
  let error = $state("");

  const active = $derived(current?.planId === id);
  const running = $derived(current?.workout ? current : null);
  const weeks = $derived(plan ? planWeeks(plan) : []);
  const days = $derived((weeks[Number(week)] ?? weeks[0])?.days ?? []);

  async function load() {
    try {
      [plan, current] = await Promise.all([getPlan(id), getActivePlan()]);
      if (!weeks[Number(week)]) week = "0";
    } catch {
      error = "This plan could not be loaded.";
    }
  }

  $effect(() => {
    if (nav.stack.length === depth) load();
  });

  async function run(action: () => Promise<void>, failure: string) {
    busy = true;
    status = error = "";
    try {
      await action();
    } catch {
      error = failure;
    }
    busy = false;
  }

  const start = () =>
    run(async () => {
      await startPlan(id);
      status = "Plan started. Your first workout is week 1, day 1.";
      await load();
    }, "The plan could not be started. Try again.");

  const copy = (original: Plan) =>
    run(async () => {
      id = await savePlan({ ...original, id: undefined, version: 1, title: copyTitle(original.title) });
      status = "Plan copied. You are now looking at the copy.";
    }, "The plan could not be copied. Try again.");

  const remove = () =>
    run(async () => {
      await deletePlan(id);
      nav.back();
      await tick();
      document.querySelector<HTMLElement>("main h1")?.focus();
    }, "The plan could not be deleted. Try again.");
</script>

<Screen title={plan?.title ?? "Plan"} leave="back">
  {#if plan}
    {const shown = $derived(plan)}
    <div class="flex items-center justify-between gap-3">
      <p class="text-ink-muted">{planLength(shown.weeks, shown.days_per_week)}</p>
      {#if active}<Badge>Active</Badge>{/if}
    </div>
    <Button disabled={busy} onclick={() => (running ? (starting = true) : start())}>
      {active ? "Start again" : "Start plan"}
    </Button>
    <div class="grid grid-cols-3 gap-2">
      <Button
        secondary
        class="px-2!"
        disabled={busy}
        onclick={() => nav.openFullScreen(PlanBuilder, { plan: shown, active })}
      >
        Edit
      </Button>
      <Button secondary class="px-2!" disabled={busy} onclick={() => copy(shown)}>Copy</Button>
      <Button secondary class="px-2!" disabled={busy} onclick={() => (deleting = true)}>Delete</Button>
    </div>
  {/if}
  <p role="status" class="empty:hidden">{status}</p>
  <p role="alert" class="font-semibold empty:hidden">{error}</p>
  {#if plan}
    <SegmentedTabs
      label="Weeks"
      items={weeks.map((_, index) => ({ value: String(index), label: `Week ${index + 1}` }))}
      bind:value={week}
    >
      <div class="flex flex-col gap-3">
        {#each days as day}
          <Card>
            <h2 class="text-lg font-bold wrap-break-word">{day.name}</h2>
            <ul class="flex flex-col gap-2">
              {#each day.items as item}
                <li>
                  <p class="font-semibold">{exerciseName(item.exercise, plan.exercises)}</p>
                  <p class="text-sm text-ink-muted">{summarize(item)}</p>
                </li>
              {/each}
            </ul>
          </Card>
        {/each}
      </div>
    </SegmentedTabs>
  {/if}
</Screen>

<ConfirmDialog
  title={active ? "Start again?" : "Stop your current plan?"}
  confirm={active ? "Start again" : "Start this plan"}
  onconfirm={start}
  bind:open={starting}
>
  {#if running}
    <p>
      You have finished {running.done} of {running.total} workouts of {running.title}. Starting
      {active ? "again" : "this plan"} stops that round and begins at week 1, day 1.
    </p>
  {/if}
</ConfirmDialog>

<ConfirmDialog title="Delete this plan?" confirm="Delete plan" onconfirm={remove} bind:open={deleting}>
  <p>
    {#if active}You are doing this plan now, so this also stops it.{/if}
    You cannot undo this.
  </p>
</ConfirmDialog>
