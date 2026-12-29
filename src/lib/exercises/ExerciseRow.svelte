<script lang="ts">
  import ListRow from "../ui/ListRow.svelte";
  import ExerciseDrawing from "./ExerciseDrawing.svelte";
  import { capitalize, type Exercise } from "./exercises";

  let { exercise, onclick }: { exercise: Exercise; onclick: () => void } = $props();
</script>

<ListRow {onclick}>
  <span aria-hidden="true" class="shrink-0 rounded-control bg-surface-raised p-1">
    <ExerciseDrawing id={exercise.id} name={exercise.name} still class="size-16" />
  </span>
  <span class="flex min-w-0 flex-col">
    <span class="font-semibold wrap-break-word">{exercise.name}</span>
    <span class="text-sm text-ink-muted">{exercise.equipment} · {capitalize(exercise.difficulty)}</span>
  </span>
</ListRow>
