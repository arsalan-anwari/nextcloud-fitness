<script lang="ts">
  import { Button } from "bits-ui";
  import type { HTMLButtonAttributes } from "svelte/elements";

  let {
    secondary = false,
    class: className,
    children,
    ...rest
  }: { secondary?: boolean } & HTMLButtonAttributes = $props();
</script>

<Button.Root
  type="button"
  class={[
    "inline-flex min-h-12 items-center justify-center gap-2 rounded-control px-6 font-semibold",
    secondary ? "border border-ink-muted text-ink" : "bg-accent text-on-accent",
    "active:opacity-80 disabled:opacity-50",
    className
  ]}
  {...rest}
>
  {@render children?.()}
</Button.Root>
