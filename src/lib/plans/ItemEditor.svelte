<script lang="ts">
  import Button from "../ui/Button.svelte";
  import NumberField from "../ui/NumberField.svelte";
  import SegmentedTabs from "../ui/SegmentedTabs.svelte";
  import { targetFor, type DraftItem } from "./draft";

  let {
    item = $bindable(),
    ondone,
    onremove
  }: { item: DraftItem; ondone: () => void; onremove: () => void } = $props();

  const unit = $derived(item.timed ? "Seconds" : "Reps");

  function setUnit(value: string) {
    const timed = value === "seconds";
    if (timed !== item.timed) Object.assign(item, { timed, ...targetFor(timed) });
  }

  function submit(event: Event) {
    event.preventDefault();
    ondone();
  }
</script>

<form class="flex flex-col gap-2" onsubmit={submit}>
  <NumberField label="Sets" bind:value={item.sets} min={1} max={20} step={1} decimals={0} required />
  <SegmentedTabs
    label="Count by"
    items={[
      { value: "reps", label: "Reps" },
      { value: "seconds", label: "Seconds" }
    ]}
    bind:value={() => unit.toLowerCase(), setUnit}
  >
    {#key item.timed}
      {const max = $derived(item.timed ? 7200 : 100)}
      <div class="grid grid-cols-2 gap-2">
        <NumberField label="{unit} from" bind:value={item.from} min={1} {max} decimals={0} required />
        <NumberField
          label="{unit} to"
          bind:value={item.to}
          min={item.from ?? 1}
          {max}
          decimals={0}
          placeholder="Optional"
        />
      </div>
    {/key}
  </SegmentedTabs>
  <NumberField label="Weight (kg)" bind:value={item.weight} max={1000} step={2.5} decimals={2} placeholder="None" />
  <NumberField label="Rest (seconds)" bind:value={item.rest} max={900} step={15} decimals={0} required />
  <Button type="submit">Done</Button>
  <Button secondary icon="delete" onclick={onremove}>Remove</Button>
</form>
