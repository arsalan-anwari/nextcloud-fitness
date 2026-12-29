<script lang="ts">
  import { Tabs } from "bits-ui";
  import type { Snippet } from "svelte";

  let {
    label,
    items,
    value = $bindable(),
    fill = false,
    children
  }: {
    label: string;
    items: { value: string; label: string }[];
    value: string;
    /** Small centred tabs, with the content in the height that is left */
    fill?: boolean;
    children: Snippet;
  } = $props();
</script>

<Tabs.Root bind:value class={["flex flex-col gap-4", fill && "min-h-0 flex-1"]}>
  <Tabs.List aria-label={label} class={["flex overflow-x-auto rounded-control bg-surface-raised", fill && "shrink-0 self-center"]}>
    {#each items as item (item.value)}
      <Tabs.Trigger
        value={item.value}
        class="min-h-12 flex-1 rounded-control px-2 whitespace-nowrap -outline-offset-3 data-[state=active]:bg-accent data-[state=active]:font-semibold data-[state=active]:text-on-accent data-[state=active]:outline-on-accent"
      >
        {item.label}
      </Tabs.Trigger>
    {/each}
  </Tabs.List>
  <Tabs.Content {value} class={["rounded-control", fill && "min-h-0 flex-1"]}>{@render children()}</Tabs.Content>
</Tabs.Root>
