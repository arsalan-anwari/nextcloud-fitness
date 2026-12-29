<script lang="ts">
  import type { HTMLAttributes } from "svelte/elements";
  import { shortServer } from "./account";
  import { currentAccount } from "./currentAccount.svelte";
  import Button from "./ui/Button.svelte";
  import Icon from "./ui/Icon.svelte";

  let { oncancel, ...rest }: { oncancel: () => void } & HTMLAttributes<HTMLDivElement> = $props();

  // Android can lose the answer of startLogin while the browser is open.
  $effect(() => {
    const interval = setInterval(currentAccount.load, 2000);
    return () => clearInterval(interval);
  });
</script>

<div role="status" class="flex flex-col items-center gap-2 py-12 text-center outline-none" {...rest}>
  <span class="mb-2 rounded-full bg-accent p-4 text-on-accent motion-safe:animate-pulse">
    <Icon name="browser" />
  </span>
  <p class="text-lg font-semibold">Sign in in your browser</p>
  <p class="max-w-full wrap-anywhere text-ink-muted empty:hidden">{shortServer(currentAccount.server)}</p>
</div>
<Button secondary onclick={oncancel}>Cancel</Button>
