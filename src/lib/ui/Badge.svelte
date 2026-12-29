<script lang="ts">
  import type { Snippet } from "svelte";

  let { filled = false, children }: { filled?: boolean; children: Snippet } = $props();
</script>

<span class={["shrink-0 rounded-full border border-accent px-3 py-0.5 text-sm", filled && "bg-accent text-on-accent"]}>
  {@render children()}
</span>
