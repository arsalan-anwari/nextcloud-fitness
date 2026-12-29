<script lang="ts">
  import { untrack } from "svelte";
  import { ARTWORK, type Side } from "../lib/body/artwork";
  import BodyMap from "../lib/body/BodyMap.svelte";
  import ExerciseFilters from "../lib/exercises/ExerciseFilters.svelte";
  import { exercises } from "../lib/exercises/exercises";
  import { exploreFilters as filters, findExercises } from "../lib/exercises/filters.svelte";
  import { nav } from "../lib/navigation/nav.svelte";
  import Button from "../lib/ui/Button.svelte";
  import Screen from "../lib/ui/Screen.svelte";
  import SegmentedTabs from "../lib/ui/SegmentedTabs.svelte";
  import ExerciseResults from "./ExerciseResults.svelte";

  let side = $state<Side>("front");
  const found = $derived(findExercises(exercises, filters));

  $effect(() => {
    const shown = untrack(() => side);
    if (filters.area && !ARTWORK[shown].muscles[filters.area]) side = shown === "front" ? "back" : "front";
  });

  function showResults(event: Event) {
    event.preventDefault();
    nav.open(ExerciseResults, {});
  }
</script>

<Screen title="Explore">
  <form class="contents" onsubmit={showResults}>
    <ExerciseFilters {filters} />
    <SegmentedTabs
      label="Side of the body"
      items={[
        { value: "front", label: "Front" },
        { value: "back", label: "Back" }
      ]}
      bind:value={side}
    >
      <div class="mx-auto max-w-64 [&_path]:scroll-mb-20">
        <BodyMap
          {side}
          selected={filters.area ? [filters.area] : []}
          onselect={(area) => (filters.area = filters.area === area ? "" : area)}
        />
      </div>
    </SegmentedTabs>
    <div class="sticky bottom-0 -mb-4 bg-surface py-2">
      <Button type="submit" class="w-full">
        Show {filters.area.toLowerCase()} exercises ({found.primary.length + found.secondary.length})
      </Button>
    </div>
  </form>
</Screen>
