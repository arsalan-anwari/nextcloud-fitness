<script lang="ts">
  import type { Snippet } from "svelte";
  import Icon, { type IconName } from "./Icon.svelte";

  let { icon = "next", onclick, children }: { icon?: IconName; onclick: () => void; children: Snippet } = $props();
</script>

<button
  type="button"
  {onclick}
  class="flex min-h-12 w-full items-center gap-3 rounded-control text-left active:opacity-80"
>
  <span class="flex min-w-0 flex-1 items-center gap-3">{@render children()}</span>
  <Icon name={icon} />
</button>
