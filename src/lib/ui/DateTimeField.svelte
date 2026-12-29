<script lang="ts">
  let {
    label,
    hideLabel = false,
    value = $bindable(),
    max
  }: { label: string; hideLabel?: boolean; value: string; max?: string } = $props();

  const id = $props.id();
</script>

<div class="flex flex-col gap-1">
  <label for={id} class={["pb-1", hideLabel && "sr-only"]}>{label}</label>
  <input {id} type="datetime-local" required {max} bind:value class="field" />
</div>
