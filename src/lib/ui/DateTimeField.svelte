<script lang="ts">
  let {
    label,
    value = $bindable(),
    max
  }: { label: string; value: string; max?: string } = $props();

  const id = $props.id();
</script>

<div class="flex flex-col gap-1">
  <label for={id}>{label}</label>
  <input {id} type="datetime-local" required {max} bind:value class="field" />
</div>
