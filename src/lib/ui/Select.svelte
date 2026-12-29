<script lang="ts">
  import { Select } from "bits-ui";
  import Icon from "./Icon.svelte";

  let {
    label,
    items,
    value = $bindable()
  }: { label: string; items: { value: string; label: string }[]; value: string } = $props();

  const selected = $derived(value ? items.find((item) => item.value === value)?.label : undefined);
</script>

<Select.Root type="single" {items} bind:value>
  <Select.Trigger
    aria-label={selected ? `${label}: ${selected}` : label}
    class="field flex min-w-0 items-center justify-between px-2 text-left text-sm [&>svg]:size-5"
  >
    <span class="truncate">{selected ?? label}</span>
    <Icon name="expand" />
  </Select.Trigger>
  <Select.Portal>
    <Select.Content
      sideOffset={4}
      collisionPadding={16}
      class="z-30 max-h-[min(24rem,var(--bits-select-content-available-height))] min-w-48 overflow-y-auto rounded-control border border-ink-muted bg-surface-raised p-1 outline-none"
    >
      <Select.Viewport>
        {#each items as item (item.value)}
          <Select.Item
            value={item.value}
            label={item.label}
            class="flex min-h-12 items-center justify-between gap-3 rounded-control px-3 outline-none data-highlighted:bg-accent data-highlighted:text-on-accent"
          >
            {item.label}
            {#if item.value === value}<Icon name="check" />{/if}
          </Select.Item>
        {/each}
      </Select.Viewport>
    </Select.Content>
  </Select.Portal>
</Select.Root>
