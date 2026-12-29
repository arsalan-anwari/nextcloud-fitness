<script lang="ts">
  import { Collapsible } from "bits-ui";
  import type { Snippet } from "svelte";
  import Icon from "./Icon.svelte";

  let { label, children }: { label: string; children: Snippet } = $props();

  let open = $state(false);
</script>

<Collapsible.Root bind:open>
  <Collapsible.Trigger
    class="flex min-h-12 w-full items-center justify-between rounded-control font-semibold [&[data-state=open]>svg]:rotate-180"
  >
    {label}
    <Icon name="expand" />
  </Collapsible.Trigger>
  <Collapsible.Content class="pt-2" oninvalidcapture={() => (open = true)}>
    {@render children()}
  </Collapsible.Content>
</Collapsible.Root>
