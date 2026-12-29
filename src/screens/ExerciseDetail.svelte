<script lang="ts">
  import BodyMap from "../lib/body/BodyMap.svelte";
  import { MUSCLE_AREAS } from "../lib/body/muscles";
  import ExerciseDrawing from "../lib/exercises/ExerciseDrawing.svelte";
  import ExerciseVideo from "../lib/exercises/ExerciseVideo.svelte";
  import { capitalize, exercises, type Exercise } from "../lib/exercises/exercises";
  import PlanDrawing from "../lib/plans/PlanDrawing.svelte";
  import Card from "../lib/ui/Card.svelte";
  import Screen from "../lib/ui/Screen.svelte";
  import type { PlanExercise } from "../lib/workouts";

  let { id, planExercise, planId }: { id: string; planExercise?: PlanExercise; planId?: string } = $props();

  type Details = Pick<Exercise, "id" | "name" | "primary_muscle" | "equipment"> & Partial<Exercise>;

  const shipped = $derived(exercises.find((exercise) => exercise.id === id));
  const exercise: Details | undefined = $derived(shipped ?? planExercise);
  const areas = (muscles: string[]) => muscles.flatMap((muscle) => MUSCLE_AREAS.get(muscle) ?? []);
</script>

{#snippet muscles(label: string, value: string, colour: string)}
  <div>
    <dt class="flex items-center gap-2 text-sm text-ink-muted">
      <span class={["size-3 shrink-0 rounded-full", colour]}></span>
      {label}
    </dt>
    <dd class="font-semibold">{value}</dd>
  </div>
{/snippet}

{#snippet drawing({ id, name }: Details)}
  {#if shipped}
    <ExerciseDrawing {id} {name} class="mx-auto w-full max-w-72" />
  {:else if planExercise && planId}
    <PlanDrawing {planId} exercise={planExercise} class="mx-auto w-full max-w-72" />
    <p class="text-sm text-ink-muted wrap-break-word">{planExercise.attribution}</p>
  {/if}
{/snippet}

<Screen title={exercise?.name ?? "Exercise"} leave="back">
  {#if exercise}
    {#if exercise.youtube_id}
      <ExerciseVideo id={exercise.youtube_id} name={exercise.name} channel={exercise.youtube_channel}>
        {@render drawing(exercise)}
      </ExerciseVideo>
    {:else}
      {@render drawing(exercise)}
    {/if}
    {#if exercise.description}<p>{exercise.description}</p>{/if}
    <Card>
      <div class="flex flex-wrap items-center gap-4">
        <div class="flex min-w-0 flex-1 basis-32 flex-col gap-3">
          <dl class="flex flex-col gap-3">
            {@render muscles("Primary", exercise.primary_muscle, "bg-accent")}
            {#if exercise.secondary_muscles?.length}
              {@render muscles("Secondary", exercise.secondary_muscles.join(", "), "bg-accent/45")}
            {/if}
          </dl>
          <p class="text-sm">
            {exercise.equipment}{#if exercise.difficulty}{" "}· {capitalize(exercise.difficulty)}{/if}
          </p>
        </div>
        <div inert class="flex w-36 max-w-full shrink-0 gap-2">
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
    <p>No details for this exercise</p>
  {/if}
</Screen>
