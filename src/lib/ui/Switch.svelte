<script lang="ts">
  import { Switch } from "bits-ui";

  let { label, checked = $bindable() }: { label: string; checked: boolean } = $props();
</script>

<label class="flex min-h-12 items-center justify-between gap-4">
  {label}
  <Switch.Root
    bind:checked
    class="group h-8 w-14 shrink-0 rounded-full border-2 border-ink-muted p-1 data-[state=checked]:border-accent data-[state=checked]:bg-accent"
  >
    <Switch.Thumb
      class="block size-5 rounded-full bg-ink-muted data-[state=checked]:translate-x-6 data-[state=checked]:bg-on-accent motion-safe:transition-transform"
    />
  </Switch.Root>
</label>
