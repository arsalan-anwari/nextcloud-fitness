<script lang="ts">
  import { Button } from "bits-ui";
  import type { HTMLButtonAttributes } from "svelte/elements";

  let { class: className, children, ...rest }: HTMLButtonAttributes = $props();
</script>

<Button.Root
  type="button"
  class={[
    "min-h-12 rounded-control bg-accent px-6 font-semibold text-on-accent",
    "active:opacity-80 disabled:opacity-50",
    "focus-visible:outline-3 focus-visible:outline-offset-2 focus-visible:outline-accent",
    className
  ]}
  {...rest}
>
  {@render children?.()}
</Button.Root>
