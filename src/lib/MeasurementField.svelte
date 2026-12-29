<script lang="ts">
  import { METRICS, type Metric } from "./measurements";
  import NumberField from "./ui/NumberField.svelte";

  let {
    metric,
    value = $bindable(),
    ...rest
  }: {
    metric: Metric;
    value: number | null;
    step?: number;
    required?: boolean;
    placeholder?: string;
  } = $props();

  const { label, unit, min, max } = $derived(METRICS[metric]);
  const symbol = $derived({ kilogram: "kg", centimeter: "cm", percent: "%" }[unit]);
</script>

<NumberField label="{label} ({symbol})" bind:value {min} {max} {...rest} />
