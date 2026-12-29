<script lang="ts">
  import ExerciseFilters from "../lib/exercises/ExerciseFilters.svelte";
  import ExerciseRow from "../lib/exercises/ExerciseRow.svelte";
  import { exercises, type Exercise } from "../lib/exercises/exercises";
  import { exploreFilters as filters, findExercises } from "../lib/exercises/filters.svelte";
  import { nav } from "../lib/navigation/nav.svelte";
  import Button from "../lib/ui/Button.svelte";
  import Screen from "../lib/ui/Screen.svelte";
  import ExerciseDetail from "./ExerciseDetail.svelte";

  const found = $derived(findExercises(exercises, filters));
  const count = $derived(found.primary.length + found.secondary.length);
  let status: HTMLElement;

  function clear() {
    filters.clear();
    status.focus();
  }
</script>

{#snippet rows(list: Exercise[])}
  <ul class="-mx-2">
    {#each list as exercise (exercise.id)}
      <li class="px-2 py-1.5 [contain-intrinsic-size:auto_5.25rem] [content-visibility:auto]">
        <ExerciseRow {exercise} onclick={() => nav.open(ExerciseDetail, { id: exercise.id })} />
      </li>
    {/each}
  </ul>
{/snippet}

<Screen title={filters.area ? `${filters.area} exercises` : "Exercises"} leave="back">
  <ExerciseFilters {filters} />
  <p bind:this={status} role="status" tabindex="-1" class="text-ink-muted outline-none">
    {count === 0 ? "No exercises match your search and filters." : `${count} ${count === 1 ? "exercise" : "exercises"}`}
  </p>
  {#if count === 0}
    <p>Try another word, choose fewer filters, or start again with the full list.</p>
    <Button onclick={clear}>Clear filters</Button>
  {:else if filters.area}
    {#if found.primary.length}
      <h2 class="text-lg font-bold">{filters.area} is the primary muscle</h2>
      {@render rows(found.primary)}
    {/if}
    {#if found.secondary.length}
      <h2 class="text-lg font-bold">{filters.area} is a secondary muscle</h2>
      {@render rows(found.secondary)}
    {/if}
  {:else}
    {@render rows(found.primary)}
  {/if}
</Screen>
