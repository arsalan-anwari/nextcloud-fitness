<script lang="ts">
  import type { Snippet } from "svelte";

  let { children }: { children: Snippet } = $props();
</script>

<div class="flex flex-col gap-3 rounded-control bg-surface-raised p-4">
  {@render children()}
</div>
