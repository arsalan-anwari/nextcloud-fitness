<script lang="ts">
  import ExerciseFilters from "../lib/exercises/ExerciseFilters.svelte";
  import ExerciseRow from "../lib/exercises/ExerciseRow.svelte";
  import { exercises, type Exercise } from "../lib/exercises/exercises";
  import { findExercises, type Filters } from "../lib/exercises/filters.svelte";
  import Button from "../lib/ui/Button.svelte";
  import Screen from "../lib/ui/Screen.svelte";

  let {
    title = "Add exercise",
    filters,
    onpick
  }: { title?: string; filters: Filters; onpick: (exercise: Exercise) => void } = $props();

  const found = $derived.by(() => {
    const { primary, secondary } = findExercises(exercises, filters);
    return [...primary, ...secondary];
  });
  let status: HTMLElement;

  function clear() {
    filters.clear();
    status.focus();
  }
</script>

<Screen {title} leave="back">
  <ExerciseFilters {filters} />
  <p bind:this={status} role="status" tabindex="-1" class={["text-ink-muted outline-none", found.length && "sr-only"]}>
    {found.length === 0
      ? "No exercises found"
      : `${found.length} ${found.length === 1 ? "exercise" : "exercises"}`}
  </p>
  {#if found.length === 0}
    <Button onclick={clear}>Clear filters</Button>
  {:else}
    <ul class="-mx-2">
      {#each found as exercise (exercise.id)}
        <li class="px-2 py-1.5 [contain-intrinsic-size:auto_5.25rem] [content-visibility:auto]">
          <ExerciseRow {exercise} onclick={() => onpick(exercise)} />
        </li>
      {/each}
    </ul>
  {/if}
</Screen>
