<script lang="ts">
  import IconButton from "./IconButton.svelte";
  import { readNumber, stepNumber } from "./number";

  let {
    label,
    value = $bindable(),
    min = 0,
    max,
    step,
    decimals = 1,
    required = false,
    placeholder
  }: {
    label: string;
    value: number | null;
    min?: number;
    max: number;
    step?: number;
    decimals?: number;
    required?: boolean;
    placeholder?: string;
  } = $props();

  const id = $props.id();
  const limits = $derived({ min, max, decimals });
  let typed = $state<string | null>(null);
  let left = $state(false);
  let announcement = $state("");

  const typedNow = $derived(typed !== null && readNumber(typed, limits).value === value ? typed : null);
  const text = $derived(typedNow ?? value?.toString() ?? "");
  const problem = $derived(
    readNumber(text, limits).error || (required && value === null ? "Enter a number" : "")
  );
  const error = $derived(left ? problem : "");

  function type(event: Event & { currentTarget: HTMLInputElement }) {
    typed = event.currentTarget.value;
    left = false;
    value = readNumber(typed, limits).value;
  }

  function leave() {
    left = true;
    if (value !== null) typed = null;
  }

  function change(by: number) {
    value = stepNumber(value, by, limits);
    typed = null;
    announcement = value.toString();
  }
</script>

<div class="flex flex-col gap-1">
  <label for={id} class="pb-1">{label}</label>
  <div class="flex items-center gap-[8px]">
    {#if step}
      <IconButton icon="minus" label="Decrease {label}" onclick={() => change(-step)} />
    {/if}
    <input
      {id}
      type="text"
      inputmode={decimals > 0 ? "decimal" : "numeric"}
      autocomplete="off"
      value={text}
      {placeholder}
      aria-required={required}
      aria-invalid={error !== ""}
      aria-describedby="{id}-error"
      oninput={type}
      onblur={leave}
      oninvalid={() => (left = true)}
      {@attach (node) => node.setCustomValidity(problem)}
      class={["field", step && "px-0! text-center text-xl font-semibold"]}
    />
    {#if step}
      <IconButton icon="plus" label="Increase {label}" onclick={() => change(step)} />
      <span role="status" class="sr-only">{announcement}</span>
    {/if}
  </div>
  <p id="{id}-error" class="min-h-5 text-sm font-semibold">{error}</p>
</div>
