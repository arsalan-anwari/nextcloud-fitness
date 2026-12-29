<script lang="ts">
  import { tick } from "svelte";
  import { currentSync } from "../lib/currentSync.svelte";
  import { Loaded } from "../lib/loaded.svelte";
  import { nav } from "../lib/navigation/nav.svelte";
  import { getLibrary } from "../lib/plans/catalog";
  import { copyTitle, planLength } from "../lib/plans/draft";
  import { addPlan, hasUpdate, libraryProblem } from "../lib/plans/library";
  import PlanWeeks from "../lib/plans/PlanWeeks.svelte";
  import Badge from "../lib/ui/Badge.svelte";
  import Button from "../lib/ui/Button.svelte";
  import ConfirmDialog from "../lib/ui/ConfirmDialog.svelte";
  import Screen from "../lib/ui/Screen.svelte";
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
    const [plans, current, library] = await Promise.all([
      listPlans(),
      getActivePlan(),
      getLibrary(false).catch(() => null)
    ]);
    const listed = library?.plans.find((plan) => plan.id === wanted);
    const exists = plans.some((plan) => plan.id === wanted);
    return {
      plan: exists ? await getPlan(wanted) : null,
      current,
      update: listed && hasUpdate(listed) ? listed.installed : null
    };
  });
  let starting = $state(false);
  let deleting = $state(false);
  let replacing = $state(false);
  let busy = $state(false);
  let status = $state("");
  let error = $state("");

  /** null when it is deleted */
  const plan = $derived(loaded.value?.plan);
  const current = $derived(loaded.value?.current);
  const active = $derived(current?.planId === id);
  const running = $derived(current?.workout ? current : null);
  const newer = $derived(loaded.value?.update);

  async function load() {
    await loaded.load();
    if (plan === null) starting = deleting = false;
    if (!newer) replacing = false;
  }

  $effect(() => {
    currentSync.workoutsVersion;
    if (nav.stack.length === depth) load();
  });

  async function run(action: () => Promise<void>, failure: string | ((error: unknown) => string)) {
    if (busy) return;
    busy = true;
    status = error = "";
    try {
      await action();
    } catch (reason) {
      status = "";
      error = typeof failure === "string" ? failure : failure(reason);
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

  const update = () =>
    run(async () => {
      status = "Updating...";
      await addPlan(id);
      await load();
      status = "Plan updated";
      await tick();
      if (document.activeElement === document.body) {
        document.querySelector<HTMLElement>("main > :not([hidden]) h1")?.focus();
      }
    }, libraryProblem);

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
      {#if active}<Badge filled>Active</Badge>{/if}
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
    {#if newer}
      {const { edited, following } = $derived(newer)}
      <Button
        secondary
        icon="sync"
        aria-disabled={busy}
        class="aria-disabled:opacity-50"
        onclick={() => (edited && !following ? (replacing = true) : update())}
      >
        Update
      </Button>
    {/if}
  {/if}
  <p role="status" class="empty:hidden">{status}</p>
  <p role="alert" class="font-semibold empty:hidden">{loaded.failed ? "This plan could not be loaded." : error}</p>
  {#if plan}
    <PlanWeeks {plan} drawings />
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

<ConfirmDialog title="Update this plan?" confirm="Update" onconfirm={update} bind:open={replacing}>
  <p>Your changed version is kept as a copy.</p>
</ConfirmDialog>

<ConfirmDialog title="Delete this plan?" confirm="Delete plan" onconfirm={remove} bind:open={deleting}>
  <p>
    {#if active}You are doing this plan now, so this also stops it.{/if}
    You cannot undo this.
  </p>
</ConfirmDialog>
