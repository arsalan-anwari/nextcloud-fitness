<script lang="ts">
  import Icon from "../ui/Icon.svelte";
  import type { PlannedDay } from "../workouts";
  import { WEEKDAYS, workoutTitle } from "./week";

  let {
    days,
    today = null,
    onpick
  }: {
    days: (Pick<PlannedDay, "weekday" | "letter"> & Partial<PlannedDay>)[];
    today?: number | null;
    onpick?: (weekday: number) => void;
  } = $props();

  const week = $derived(
    WEEKDAYS.map((name, index) => {
      const day = days.find(({ weekday }) => weekday === index + 1);
      const isToday = today === index + 1;
      const what = day ? workoutTitle(day.letter) : "rest";
      const state = day?.done ? ", done" : day?.missed ? ", missed" : "";
      return { name, day, isToday, label: `${name}${isToday ? ", today" : ""}: ${what}${state}` };
    })
  );
</script>

{#snippet cell({ name, day, isToday }: (typeof week)[number])}
  <span aria-hidden="true" class="flex w-full flex-col items-center gap-1">
    <span class={["text-sm", isToday ? "font-bold" : "text-ink-muted"]}>{name[0]}</span>
    <span
      class={[
        "grid min-h-9 w-full grid-cols-1 place-items-center rounded-control border font-semibold [&>svg]:size-5 [&>svg]:max-w-full",
        isToday ? "border-accent bg-accent text-on-accent" : day ? "border-ink-muted" : "border-transparent text-ink-muted"
      ]}
    >
      {#if day?.done}<Icon name="check" />{:else}{day ? `${day.letter}${day.missed ? "!" : ""}` : "–"}{/if}
    </span>
  </span>
{/snippet}

<ul class="grid grid-cols-7 gap-1">
  {#each week as day, index}
    <li>
      {#if onpick}
        <button
          type="button"
          aria-label={day.label}
          class="min-h-12 w-full rounded-control active:opacity-80"
          onclick={() => onpick(index + 1)}
        >
          {@render cell(day)}
        </button>
      {:else}
        <span class="sr-only">{day.label}</span>
        {@render cell(day)}
      {/if}
    </li>
  {/each}
</ul>
