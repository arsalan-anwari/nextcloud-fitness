<script lang="ts">
  import { onMount, tick } from "svelte";
  import { formatDate, formatValue } from "../lib/format";
  import { history, type Entry } from "../lib/history.svelte";
  import LoadFailed from "../lib/LoadFailed.svelte";
  import MeasurementChart, { RANGES } from "../lib/MeasurementChart.svelte";
  import { deleteMeasurement, METRIC_NAMES, METRICS, type Metric } from "../lib/measurements";
  import { nav } from "../lib/navigation/nav.svelte";
  import Button from "../lib/ui/Button.svelte";
  import Dialog from "../lib/ui/Dialog.svelte";
  import Icon from "../lib/ui/Icon.svelte";
  import ListRow from "../lib/ui/ListRow.svelte";
  import Screen from "../lib/ui/Screen.svelte";
  import SegmentedTabs from "../lib/ui/SegmentedTabs.svelte";
  import Select from "../lib/ui/Select.svelte";
  import EditEntry from "./EditEntry.svelte";
  import LogEntry from "./LogEntry.svelte";

  let chosen = $state<string>("weight");
  let range = $state("quarter");
  let openMonths = $state<Record<string, boolean>>({});
  let editing = $state.raw<Entry | null>(null);
  let deleting = $state.raw<Entry | null>(null);
  let deleteProblem = $state("");
  let entriesHeading = $state<HTMLElement>();

  const metrics = $derived(METRIC_NAMES.filter((metric) => history.entries?.[metric]));
  const metric = $derived(metrics.includes(chosen as Metric) ? (chosen as Metric) : metrics[0]);
  const entries = $derived(history.entries?.[metric] ?? []);
  const months = $derived.by(() => {
    const byMonth = new Map<string, Entry[]>();
    for (const entry of entries.toReversed()) {
      const date = new Date(entry.time);
      const month = `${date.getFullYear()}-${date.getMonth()}`;
      if (!byMonth.has(month)) byMonth.set(month, []);
      byMonth.get(month)!.push(entry);
    }
    return [...byMonth];
  });

  onMount(history.load);

  async function remove() {
    try {
      await deleteMeasurement(deleting!.id);
    } catch (error) {
      console.error(error);
      deleteProblem = "The entry could not be deleted. Try again.";
      return;
    }
    await history.load();
    deleting = null;
    await tick();
    entriesHeading?.focus();
  }
</script>

<Screen title="Measurements" leave="back">
  {#if history.failed}
    <LoadFailed what="measurements" retry={history.load} />
  {/if}
  {#if metric}
    {#if metrics.length > 1}
      <Select
        label="Measurement"
        items={metrics.map((name) => ({ value: name, label: METRICS[name].label }))}
        bind:value={() => metric, (value) => (chosen = value)}
      />
    {:else}
      <h2 class="text-xl font-bold">{METRICS[metric].label}</h2>
    {/if}
    <SegmentedTabs label="Period" items={RANGES} bind:value={range}>
      <MeasurementChart {metric} {entries} {range} />
    </SegmentedTabs>
  {:else if history.entries}
    <p>No measurements yet. Log your weight or waist to see how it changes over time.</p>
  {/if}
  <Button onclick={() => nav.openFullScreen(LogEntry, {})}>Log measurements</Button>
  {#if metric}
    <div>
      <h2 bind:this={entriesHeading} tabindex="-1" class="text-xl font-bold outline-none">Entries</h2>
      <p class="text-ink-muted">Tap an entry to change or delete it.</p>
    </div>
    <div>
      {#each months as [month, items], index (`${metric} ${month}`)}
        <details
          open={openMonths[month] ?? index === 0}
          ontoggle={(event) => (openMonths[month] = event.currentTarget.open)}
          class="group"
        >
          <summary class="flex min-h-12 items-center justify-between rounded-control font-semibold">
            {formatDate(items[0].time, { month: "long", year: "numeric" })}
            <span class="group-open:rotate-180"><Icon name="expand" /></span>
          </summary>
          {#if openMonths[month] ?? index === 0}
            <ul>
              {#each items as entry (entry.id)}
                <li>
                  <ListRow onclick={() => (editing = entry)}>
                    <span class="flex-1 text-ink-muted">
                      {formatDate(entry.time, { dateStyle: "medium", timeStyle: "short" })}
                    </span>
                    <span class="font-semibold tabular-nums">{formatValue(metric, entry.value)}</span>
                  </ListRow>
                </li>
              {/each}
            </ul>
          {/if}
        </details>
      {/each}
    </div>
  {/if}
</Screen>

<Dialog
  title="Change {editing ? METRICS[editing.metric].label.toLowerCase() : ''}"
  bind:open={() => editing !== null, () => (editing = null)}
>
  {#if editing}
    <EditEntry
      entry={editing}
      close={() => (editing = null)}
      remove={() => {
        deleteProblem = "";
        deleting = editing;
        editing = null;
      }}
    />
  {/if}
</Dialog>

<Dialog title="Delete this entry?" bind:open={() => deleting !== null, () => (deleting = null)}>
  {#if deleting}
    <p>
      {METRICS[deleting.metric].label}
      {formatValue(deleting.metric, deleting.value)} on {formatDate(deleting.time)}. You cannot undo this.
    </p>
    <p role="alert" class="font-semibold empty:hidden">{deleteProblem}</p>
    <Button secondary onclick={() => (deleting = null)}>Keep</Button>
    <Button onclick={remove}>Delete</Button>
  {/if}
</Dialog>
