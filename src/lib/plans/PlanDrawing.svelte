<script lang="ts">
  import type { ClassValue } from "svelte/elements";
  import { currentSync } from "../currentSync.svelte";
  import ExerciseDrawing from "../exercises/ExerciseDrawing.svelte";
  import { Loaded } from "../loaded.svelte";
  import type { PlanExercise } from "../workouts";
  import { loadDrawing } from "./library";

  let {
    planId,
    exercise,
    still,
    class: className
  }: { planId: string; exercise: PlanExercise; still?: boolean; class?: ClassValue } = $props();

  const frames = new Loaded(() => loadDrawing(planId, exercise.id));

  $effect(() => {
    currentSync.workoutsVersion;
    frames.load();
  });
</script>

{#if frames.value?.length}
  <ExerciseDrawing id={exercise.id} name={exercise.name} frames={frames.value} {still} class={className} />
{:else if !frames.value && !frames.failed}
  <div class={className}><div class="aspect-square"></div></div>
{/if}
