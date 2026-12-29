<script lang="ts">
  import { formatValue } from "../lib/format";
  import { history } from "../lib/history.svelte";
  import MeasurementField from "../lib/MeasurementField.svelte";
  import {
    addMeasurement,
    entriesToSave,
    METRIC_NAMES,
    METRICS,
    type Metric,
    type TypedValues
  } from "../lib/measurements";
  import { nav } from "../lib/navigation/nav.svelte";
  import Button from "../lib/ui/Button.svelte";
  import Card from "../lib/ui/Card.svelte";
  import { toDateTimeInput, toRfc3339 } from "../lib/ui/datetime";
  import DateTimeField from "../lib/ui/DateTimeField.svelte";
  import Expandable from "../lib/ui/Expandable.svelte";
  import Icon from "../lib/ui/Icon.svelte";
  import Screen from "../lib/ui/Screen.svelte";
  import Switch from "../lib/ui/Switch.svelte";

  // A sync must not change the values on the screen while the user is typing.
  const opened = history.entries;
  const entries = $derived(opened ?? history.entries);

  let now = $state(toDateTimeInput(new Date()));
  let chosenTime = $state<string | null>(null);
  let typed = $state<TypedValues>({});
  let weightChoice = $state<boolean | null>(null);
  let saved = $state<TypedValues>({});
  let problem = $state("");
  let saving = $state(false);

  const lastWeight = $derived(entries?.weight?.at(-1));
  const weight = $derived(typed.weight === undefined ? (lastWeight?.value ?? null) : typed.weight);
  const typedOther = $derived(METRIC_NAMES.some((metric) => metric !== "weight" && typed[metric] != null));
  const toSave = $derived(
    entriesToSave(typed, lastWeight?.value, typedOther ? weightChoice : null).filter(({ metric }) => !(metric in saved))
  );

  const updateNow = () => (now = toDateTimeInput(new Date()));

  function lastText(metric: Metric) {
    const last = entries?.[metric]?.at(-1);
    return last && `Last: ${formatValue(metric, last.value)}`;
  }

  function setWeight(value: number | null) {
    typed.weight = value;
    weightChoice = null;
  }

  async function save(event: SubmitEvent) {
    event.preventDefault();
    if (saving) return;
    problem = "";
    if (toSave.length === 0) {
      problem = "Enter at least one measurement.";
      return;
    }
    saving = true;
    const stack = nav.stack;
    const measuredAt = toRfc3339(chosenTime === null ? new Date() : new Date(chosenTime));
    const failed: Metric[] = [];
    for (const { metric, value } of toSave) {
      try {
        await addMeasurement({ metric, value, measuredAt });
        saved[metric] = value;
      } catch (error) {
        console.error(error);
        failed.push(metric);
      }
    }
    await history.load();
    saving = false;
    if (failed.length > 0) {
      const names = failed.map((metric) => METRICS[metric].label);
      problem = `Not saved: ${new Intl.ListFormat("en").format(names)}. Try again.`;
    } else if (nav.stack === stack) {
      nav.back();
    }
  }
</script>

<svelte:document onvisibilitychange={updateNow} />

{#snippet savedValue(metric: Metric)}
  <p class="flex min-h-12 items-center gap-2">
    <Icon name="check" />{METRICS[metric].label} {formatValue(metric, saved[metric]!)}, saved
  </p>
{/snippet}

<Screen title="Log" leave="close">
  <form onsubmit={save} oninput={() => (problem = "")} onfocusin={updateNow} class="flex flex-col gap-4">
    <DateTimeField
      label="Date and time"
      hideLabel
      max={now}
      bind:value={() => chosenTime ?? now, (value) => (chosenTime = value)}
    />
    <Card>
      {#if saved.weight}
        {@render savedValue("weight")}
      {:else}
        <div class="-mb-3">
          <MeasurementField metric="weight" step={0.1} bind:value={() => weight, setWeight} />
        </div>
      {/if}
    </Card>
    <Card>
      <Expandable label="More">
        {#each METRIC_NAMES.filter((metric) => metric !== "weight") as metric (metric)}
          {#if saved[metric]}
            {@render savedValue(metric)}
          {:else}
            <MeasurementField
              {metric}
              placeholder={lastText(metric)}
              bind:value={() => typed[metric] ?? null, (value) => (typed[metric] = value)}
            />
          {/if}
        {/each}
      </Expandable>
    </Card>
    {#if lastWeight && typed.weight === undefined && typedOther && !saved.weight}
      <Switch
        label="Also save weight {formatValue('weight', lastWeight.value)}"
        bind:checked={() => weightChoice ?? false, (checked) => (weightChoice = checked)}
      />
    {/if}
    <p id="to-save" class="sr-only">
      {#if toSave.length > 0}
        To save: {toSave
          .map(({ metric, value }) => `${METRICS[metric].label} ${formatValue(metric, value)}`)
          .join(", ")}
      {:else}
        Nothing to save yet
      {/if}
    </p>
    <p role="alert" class="font-semibold empty:hidden">{problem}</p>
    <Button type="submit" icon="check" disabled={saving} aria-describedby="to-save">Save</Button>
  </form>
</Screen>
