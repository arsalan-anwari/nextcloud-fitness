<script lang="ts">
  import Card from "../ui/Card.svelte";
  import SegmentedTabs from "../ui/SegmentedTabs.svelte";
  import type { Plan } from "../workouts";
  import { exerciseName, planWeeks, summarize } from "./draft";
  import PlanDrawing from "./PlanDrawing.svelte";
  import { weekdayName, weekWorkouts, workoutName, workoutTitle } from "./week";
  import WeekStrip from "./WeekStrip.svelte";

  let { plan, drawings = false }: { plan: Plan; /** Only a plan on this phone has them */ drawings?: boolean } =
    $props();

  let chosen = $state("0");
  const weeks = $derived(planWeeks(plan));
  const week = $derived(weeks[Number(chosen)] ? chosen : "0");
</script>

<SegmentedTabs
  label="Weeks"
  items={weeks.map((_, index) => ({ value: String(index), label: `Week ${index + 1}` }))}
  bind:value={() => week, (value) => (chosen = value)}
>
  <div class="flex flex-col gap-3">
    <WeekStrip days={weeks[Number(week)].days} />
    {#each weekWorkouts(weeks[Number(week)].days) as day (day.letter)}
      {const name = $derived(workoutName(day.name))}
      <Card>
        <div>
          <h2 class="text-lg font-bold wrap-break-word">{workoutTitle(day.letter)}{name && `: ${name}`}</h2>
          <p class="text-sm text-ink-muted">{day.weekdays.map(weekdayName).join(", ")}</p>
        </div>
        <ul class="flex flex-col gap-2">
          {#each day.items as item}
            {const own = $derived(drawings && plan.exercises?.find(({ id }) => id === item.exercise))}
            <li class="flex items-center gap-3">
              <div class="min-w-0 flex-1">
                <p class="font-semibold wrap-break-word">{exerciseName(item.exercise, plan.exercises)}</p>
                <p class="text-sm text-ink-muted">{summarize(item)}</p>
              </div>
              {#if own}
                <div aria-hidden="true"><PlanDrawing planId={plan.id} exercise={own} still class="size-16" /></div>
              {/if}
            </li>
          {/each}
        </ul>
      </Card>
    {/each}
  </div>
</SegmentedTabs>
