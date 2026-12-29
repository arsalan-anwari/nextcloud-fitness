<script lang="ts">
  import { tick } from "svelte";
  import { currentSync } from "../lib/currentSync.svelte";
  import { Loaded } from "../lib/loaded.svelte";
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
    listPlans,
    savePlan,
    startPlan,
    type Plan
  } from "../lib/workouts";
  import PlanBuilder from "./PlanBuilder.svelte";

  let { id }: { id: string } = $props();

  const depth = nav.stack.length;
  const loaded = new Loaded(async () => {
    const wanted = id;
    const [plans, current] = await Promise.all([listPlans(), getActivePlan()]);
    const exists = plans.some((plan) => plan.id === wanted);
    return { plan: exists ? await getPlan(wanted) : null, current };
  });
  let week = $state("0");
  let starting = $state(false);
  let deleting = $state(false);
  let busy = $state(false);
  let status = $state("");
  let error = $state("");

  /** null when it is deleted */
  const plan = $derived(loaded.value?.plan);
  const current = $derived(loaded.value?.current);
  const active = $derived(current?.planId === id);
  const running = $derived(current?.workout ? current : null);
  const weeks = $derived(plan ? planWeeks(plan) : []);
  const days = $derived((weeks[Number(week)] ?? weeks[0])?.days ?? []);

  async function load() {
    await loaded.load();
    if (!weeks[Number(week)]) week = "0";
    if (plan === null) starting = deleting = false;
  }

  $effect(() => {
    currentSync.workoutsVersion;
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
      status = "Plan started";
      await load();
    }, "The plan could not be started. Try again.");

  const copy = (original: Plan) =>
    run(async () => {
      id = await savePlan({ ...original, id: undefined, version: 1, title: copyTitle(original.title) });
      status = "Plan copied";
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
    <Button icon="play" disabled={busy} onclick={() => (running ? (starting = true) : start())}>
      {active ? "Start again" : "Start"}
    </Button>
    <div class="flex flex-wrap gap-2 *:flex-1">
      <Button
        secondary
        icon="edit"
        class="px-2!"
        disabled={busy}
        onclick={() => nav.openFullScreen(PlanBuilder, { plan: shown, active })}
      >
        Edit
      </Button>
      <Button secondary icon="copy" class="px-2!" disabled={busy} onclick={() => copy(shown)}>Copy</Button>
      <Button secondary icon="delete" class="px-2!" disabled={busy} onclick={() => (deleting = true)}>Delete</Button>
    </div>
  {/if}
  <p role="status" class="empty:hidden">{status}</p>
  <p role="alert" class="font-semibold empty:hidden">{loaded.failed ? "This plan could not be loaded." : error}</p>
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
  {:else if plan === null}
    <p>This plan was deleted</p>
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
      You have done {running.done} of {running.total} workouts of {running.title}. This ends that round.
    </p>
  {/if}
</ConfirmDialog>

<ConfirmDialog title="Delete this plan?" confirm="Delete plan" onconfirm={remove} bind:open={deleting}>
  <p>
    {#if active}You are doing this plan now, so this also stops it.{/if}
    You cannot undo this.
  </p>
</ConfirmDialog>
