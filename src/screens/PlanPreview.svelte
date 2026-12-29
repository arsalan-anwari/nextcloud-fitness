<script lang="ts">
  import { nav } from "../lib/navigation/nav.svelte";
  import type { PlanSummary } from "../lib/plans/catalog";
  import { addPlan, libraryProblem, openPreview, planFacts } from "../lib/plans/library";
  import PlanWeeks from "../lib/plans/PlanWeeks.svelte";
  import Button from "../lib/ui/Button.svelte";
  import Screen from "../lib/ui/Screen.svelte";
  import type { Plan } from "../lib/workouts";
  import PlanDetail from "./PlanDetail.svelte";

  let { summary }: { summary: PlanSummary } = $props();

  let plan = $state.raw<Plan>();
  let loading = $state(false);
  let adding = $state(false);
  let problem = $state("");
  const shown = $derived(plan ?? summary);

  async function load() {
    loading = true;
    problem = "";
    try {
      plan = await openPreview(summary.id);
    } catch (error) {
      problem = libraryProblem(error);
    }
    loading = false;
  }

  load();

  async function add() {
    if (adding) return;
    adding = true;
    problem = "";
    const stack = nav.stack;
    try {
      await addPlan(summary.id);
      if (nav.stack === stack) {
        nav.back();
        nav.open(PlanDetail, { id: summary.id });
      }
    } catch (error) {
      problem = libraryProblem(error);
    }
    adding = false;
  }
</script>

<Screen title={shown.title} leave="back">
  <p class="text-ink-muted">{planFacts(shown)}</p>
  <p class="wrap-break-word">{shown.summary}</p>
  <Button icon="download" aria-disabled={adding} class="aria-disabled:opacity-50" onclick={add}>
    {adding ? "Adding..." : "Add to my plans"}
  </Button>
  <p role="status" class="text-ink-muted empty:hidden">{loading ? "Loading..." : ""}</p>
  <p role="alert" class="font-semibold empty:hidden">{problem}</p>
  {#if plan}
    <PlanWeeks {plan} />
    <p class="text-sm wrap-anywhere text-ink-muted">{[plan.author, plan.license].filter(Boolean).join(", ")}</p>
  {:else if !loading}
    <Button secondary icon="sync" onclick={load}>Try again</Button>
  {/if}
</Screen>
