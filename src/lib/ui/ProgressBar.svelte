<script lang="ts">
  import { Progress } from "bits-ui";

  let { label, value, max }: { label: string; value: number; max: number } = $props();
</script>

<Progress.Root
  aria-label={label}
  {value}
  {max}
  class="h-3 overflow-hidden rounded-full border border-accent"
>
  <div class="h-full bg-accent" style:width="{(100 * value) / max}%"></div>
</Progress.Root>
