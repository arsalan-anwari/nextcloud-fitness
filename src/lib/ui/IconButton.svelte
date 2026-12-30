<script lang="ts">
  import { Button } from "bits-ui";
  import type { HTMLButtonAttributes } from "svelte/elements";
  import Icon, { type IconName } from "./Icon.svelte";

  let { icon, label, ...rest }: { icon: IconName; label: string } & HTMLButtonAttributes = $props();
</script>

<Button.Root
  type="button"
  aria-label={label}
  class="grid size-[48px] shrink-0 place-items-center rounded-control active:bg-surface-raised disabled:opacity-50"
  {...rest}
>
  <Icon name={icon} />
</Button.Root>
