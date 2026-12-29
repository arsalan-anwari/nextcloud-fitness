<script lang="ts">
  let { label, value, note }: { label: string; value: string; note: string } = $props();
</script>

<div class="flex flex-1 flex-col gap-1 rounded-control bg-surface-raised p-4">
  <p class="text-ink-muted">{label}</p>
  <p class="text-2xl font-bold">{value}</p>
  <p class="text-sm text-ink-muted">{note}</p>
</div>
