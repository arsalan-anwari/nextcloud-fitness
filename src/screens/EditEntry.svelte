<script lang="ts">
  import { history, type Entry } from "../lib/history.svelte";
  import MeasurementField from "../lib/MeasurementField.svelte";
  import { editMeasurement } from "../lib/measurements";
  import Button from "../lib/ui/Button.svelte";
  import { toDateTimeInput, toRfc3339 } from "../lib/ui/datetime";
  import DateTimeField from "../lib/ui/DateTimeField.svelte";

  let { entry, close, remove }: { entry: Entry; close: () => void; remove: () => void } = $props();

  // svelte-ignore state_referenced_locally
  const { id, metric, measuredAt, value: oldValue } = entry;
  const oldTime = toDateTimeInput(new Date(measuredAt));

  let value = $state<number | null>(oldValue);
  let time = $state(oldTime);
  let problem = $state("");

  async function save(event: SubmitEvent) {
    event.preventDefault();
    if (value === null) return;
    try {
      await editMeasurement({
        id,
        value,
        measuredAt: time === oldTime ? measuredAt : toRfc3339(new Date(time))
      });
    } catch (error) {
      console.error(error);
      problem = "The change could not be saved. Try again.";
      return;
    }
    await history.load();
    close();
  }
</script>

<form onsubmit={save} class="flex flex-col gap-4">
  <MeasurementField {metric} step={0.1} required bind:value />
  <DateTimeField label="Date and time" hideLabel max={toDateTimeInput(new Date())} bind:value={time} />
  <p role="alert" class="font-semibold empty:hidden">{problem}</p>
  <Button type="submit" icon="check">Save</Button>
  <Button secondary icon="delete" onclick={remove}>Delete</Button>
</form>
