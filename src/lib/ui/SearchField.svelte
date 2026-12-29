<script lang="ts">
  import Icon from "./Icon.svelte";

  let { label, value = $bindable() }: { label: string; value: string } = $props();
</script>

<div class="relative">
  <span class="pointer-events-none absolute inset-y-0 left-3 flex items-center text-ink-muted">
    <Icon name="search" />
  </span>
  <input
    type="search"
    enterkeyhint="search"
    aria-label={label}
    placeholder={label}
    bind:value
    class="field pl-11 [&::-webkit-search-cancel-button]:hidden"
  />
</div>
