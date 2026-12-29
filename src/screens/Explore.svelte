<script lang="ts">
  import { untrack } from "svelte";
  import { ARTWORK, type Side } from "../lib/body/artwork";
  import BodyMap from "../lib/body/BodyMap.svelte";
  import ExerciseFilters from "../lib/exercises/ExerciseFilters.svelte";
  import { exercises } from "../lib/exercises/exercises";
  import { exploreFilters as filters, findExercises } from "../lib/exercises/filters.svelte";
  import { nav } from "../lib/navigation/nav.svelte";
  import Button from "../lib/ui/Button.svelte";
  import Dialog from "../lib/ui/Dialog.svelte";
  import IconButton from "../lib/ui/IconButton.svelte";
  import Screen from "../lib/ui/Screen.svelte";
  import SegmentedTabs from "../lib/ui/SegmentedTabs.svelte";
  import ExerciseResults from "./ExerciseResults.svelte";

  let side = $state<Side>("front");
  let filtering = $state(false);
  const found = $derived(findExercises(exercises, filters));

  $effect(() => {
    const shown = untrack(() => side);
    if (filters.area && !ARTWORK[shown].muscles[filters.area]) side = shown === "front" ? "back" : "front";
  });

  const showResults = () => nav.open(ExerciseResults, {});

  function closeFilters(event: Event) {
    event.preventDefault();
    filtering = false;
  }
</script>

<Screen title="Explore" fill>
  {#snippet actions()}
    <span class="relative">
      <IconButton
        icon="filter"
        label={filters.count ? `Filters, ${filters.count} on` : "Filters"}
        onclick={() => (filtering = true)}
      />
      {#if filters.count}
        <span
          aria-hidden="true"
          class="pointer-events-none absolute top-0 right-0 grid size-5 place-items-center rounded-full bg-accent text-xs font-semibold text-on-accent"
        >
          {filters.count}
        </span>
      {/if}
    </span>
  {/snippet}
  <SegmentedTabs
    label="Side of the body"
    items={[
      { value: "front", label: "Front" },
      { value: "back", label: "Back" }
    ]}
    fill
    bind:value={side}
  >
    <BodyMap
      {side}
      selected={filters.area ? [filters.area] : []}
      onselect={(area) => (filters.area = filters.area === area ? "" : area)}
      class="size-full"
    />
  </SegmentedTabs>
  <Button class="shrink-0" onclick={showResults}>
    Show {filters.area.toLowerCase()} exercises ({found.primary.length + found.secondary.length})
  </Button>
</Screen>

<Dialog title="Filters" startOnTitle bind:open={filtering}>
  <form class="flex flex-col gap-4" onsubmit={closeFilters}>
    <ExerciseFilters {filters} />
    <div class="flex gap-2 *:flex-1">
      <Button secondary onclick={() => filters.clear()}>Clear</Button>
      <Button type="submit">Done</Button>
    </div>
  </form>
</Dialog>
