<script lang="ts">
  import { untrack } from "svelte";
  import { MUSCLE_AREAS } from "../lib/body/muscles";
  import ExerciseFilters from "../lib/exercises/ExerciseFilters.svelte";
  import ExerciseRow from "../lib/exercises/ExerciseRow.svelte";
  import { exercises } from "../lib/exercises/exercises";
  import { Filters, findExercises } from "../lib/exercises/filters.svelte";
  import { nav } from "../lib/navigation/nav.svelte";
  import { plural } from "../lib/session.svelte";
  import Button from "../lib/ui/Button.svelte";
  import Screen from "../lib/ui/Screen.svelte";

  let { muscle = "", onpick }: { muscle?: string; onpick: (id: string) => void } = $props();

  const filters = new Filters();
  filters.area = untrack(() => MUSCLE_AREAS.get(muscle)?.[0] ?? "");

  const found = $derived(findExercises(exercises, filters));
  const list = $derived([...found.primary, ...found.secondary]);

  function pick(id: string) {
    nav.back();
    onpick(id);
  }
</script>

<Screen title="Swap exercise" leave="back">
  <ExerciseFilters {filters} />
  <p role="status" class="text-ink-muted">
    {list.length ? plural(list.length, "exercise") : "No exercises match your search and filters."}
  </p>
  {#if !list.length && filters.area}
    <Button secondary onclick={() => (filters.area = "")}>Search all muscles</Button>
  {/if}
  <ul class="-mx-2">
    {#each list as exercise (exercise.id)}
      <li class="px-2 py-1.5 [contain-intrinsic-size:auto_5.25rem] [content-visibility:auto]">
        <ExerciseRow {exercise} onclick={() => pick(exercise.id)} />
      </li>
    {/each}
  </ul>
</Screen>
