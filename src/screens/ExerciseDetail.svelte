<script lang="ts">
  import BodyMap from "../lib/body/BodyMap.svelte";
  import { MUSCLE_AREAS } from "../lib/body/muscles";
  import ExerciseDrawing from "../lib/exercises/ExerciseDrawing.svelte";
  import { capitalize, exercises, type Exercise } from "../lib/exercises/exercises";
  import Card from "../lib/ui/Card.svelte";
  import Screen from "../lib/ui/Screen.svelte";
  import type { PlanExercise } from "../lib/workouts";

  let { id, planExercise }: { id: string; planExercise?: PlanExercise } = $props();

  type Details = Pick<Exercise, "id" | "name" | "primary_muscle" | "equipment"> & Partial<Exercise>;

  const shipped = $derived(exercises.find((exercise) => exercise.id === id));
  const exercise: Details | undefined = $derived(shipped ?? planExercise);
  const areas = (muscles: string[]) => muscles.flatMap((muscle) => MUSCLE_AREAS.get(muscle) ?? []);
</script>

{#snippet fact(label: string, value: string, colour?: string)}
  <div>
    <dt class="flex items-center gap-2 text-sm text-ink-muted">
      {#if colour}<span class={["size-3 shrink-0 rounded-full", colour]}></span>{/if}
      {label}
    </dt>
    <dd class="font-semibold">{value}</dd>
  </div>
{/snippet}

<Screen title={exercise?.name ?? "Exercise"} leave="back">
  {#if exercise}
    {#if shipped}
      <figure class="flex flex-col gap-2">
        <ExerciseDrawing id={exercise.id} name={exercise.name} class="mx-auto w-full max-w-72" />
        <figcaption class="text-center text-xs text-ink-muted">
          <p>Drawing by Bryl Lim, based on Everkinetic, changed.</p>
          <p>CC BY-SA 4.0: creativecommons.org/licenses/by-sa/4.0</p>
        </figcaption>
      </figure>
    {/if}
    {#if exercise.description}<p>{exercise.description}</p>{/if}
    <Card>
      <div class="flex items-center gap-4">
        <dl class="flex min-w-0 flex-1 flex-col gap-3">
          {@render fact("Primary muscle", exercise.primary_muscle, "bg-accent")}
          {#if exercise.secondary_muscles?.length}
            {@render fact("Secondary muscles", exercise.secondary_muscles.join(", "), "bg-accent/45")}
          {/if}
          {@render fact("Equipment", exercise.equipment)}
          {#if exercise.difficulty}{@render fact("Difficulty", capitalize(exercise.difficulty))}{/if}
        </dl>
        <div inert class="flex w-36 shrink-0 gap-2">
          {#each ["front", "back"] as const as side (side)}
            <BodyMap
              {side}
              selected={areas([exercise.primary_muscle])}
              secondary={areas(exercise.secondary_muscles ?? [])}
              onselect={() => {}}
            />
          {/each}
        </div>
      </div>
    </Card>
    {#if exercise.steps?.length}
      <section class="flex flex-col gap-2">
        <h2 class="text-lg font-bold">Steps</h2>
        <ol class="flex list-decimal flex-col gap-2 pl-6">
          {#each exercise.steps as step}<li>{step}</li>{/each}
        </ol>
      </section>
    {/if}
    {#if exercise.mistakes?.length}
      <section class="flex flex-col gap-2">
        <h2 class="text-lg font-bold">Common mistakes</h2>
        <ul class="flex list-disc flex-col gap-2 pl-6">
          {#each exercise.mistakes as mistake}<li>{mistake}</li>{/each}
        </ul>
      </section>
    {/if}
  {:else}
    <p>There are no details for this exercise in the app.</p>
  {/if}
</Screen>
