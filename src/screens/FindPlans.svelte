<script lang="ts">
  import { currentSync } from "../lib/currentSync.svelte";
  import { Loaded } from "../lib/loaded.svelte";
  import { nav } from "../lib/navigation/nav.svelte";
  import { getLibrary, type LibraryPlan } from "../lib/plans/catalog";
  import { LEVELS, libraryProblem, planFacts } from "../lib/plans/library";
  import Button from "../lib/ui/Button.svelte";
  import Card from "../lib/ui/Card.svelte";
  import ListRow from "../lib/ui/ListRow.svelte";
  import Screen from "../lib/ui/Screen.svelte";
  import SegmentedTabs from "../lib/ui/SegmentedTabs.svelte";
  import PlanDetail from "./PlanDetail.svelte";
  import PlanPreview from "./PlanPreview.svelte";

  const depth = nav.stack.length;
  const levels = [["all", "All"], ...Object.entries(LEVELS)].map(([value, label]) => ({ value, label }));
  /** The saved list, so it is there at once and also when offline */
  const library = new Loaded(() => getLibrary(false));
  let level = $state("all");
  let refreshing = $state(false);
  let problem = $state("");

  const plans = $derived(library.value?.plans ?? []);
  const shown = $derived(plans.filter((plan) => level === "all" || plan.level === level));

  async function refresh() {
    refreshing = true;
    problem = "";
    try {
      const { error } = await getLibrary(true);
      if (error) problem = libraryProblem(error);
    } catch (error) {
      problem = libraryProblem(error);
    }
    await library.load();
    if (library.failed) problem = libraryProblem("storage");
    refreshing = false;
  }

  refresh();

  $effect(() => {
    currentSync.workoutsVersion;
    if (nav.stack.length === depth) library.load();
  });

  function open(plan: LibraryPlan) {
    if (plan.installed) nav.open(PlanDetail, { id: plan.id });
    else nav.open(PlanPreview, { summary: plan });
  }
</script>

<Screen title="Find plans" leave="back">
  {#if plans.length}
    <SegmentedTabs label="Level" items={levels} bind:value={level}>
      {#if shown.length}
        <ul class="flex flex-col gap-3">
          {#each shown as plan (plan.id)}
            <li>
              <Card>
                <ListRow icon={plan.installed ? "check" : "next"} onclick={() => open(plan)}>
                  <span class="flex min-w-0 flex-1 flex-col">
                    <span class="font-semibold wrap-break-word">{plan.title}</span>
                    <span class="text-sm text-ink-muted">{planFacts(plan)}</span>
                  </span>
                  {#if plan.installed}<span class="sr-only">Added</span>{/if}
                </ListRow>
              </Card>
            </li>
          {/each}
        </ul>
      {:else}
        <p class="text-ink-muted">No plans yet</p>
      {/if}
    </SegmentedTabs>
  {:else}
    <p role="status" class="text-ink-muted empty:hidden">
      {refreshing ? "Loading..." : problem ? "" : "No plans yet"}
    </p>
    <p role="alert" class="font-semibold empty:hidden">{problem}</p>
    {#if problem}<Button secondary icon="sync" onclick={refresh}>Try again</Button>{/if}
  {/if}
</Screen>
