<script lang="ts">
  import type { Snippet } from "svelte";

  let { children }: { children: Snippet } = $props();
</script>

<span class="shrink-0 rounded-full border border-accent px-3 py-0.5 text-sm">{@render children()}</span>
