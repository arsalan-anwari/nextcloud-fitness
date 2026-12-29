<script lang="ts">
  import type { Snippet } from "svelte";
  import { nav } from "../navigation/nav.svelte";
  import IconButton from "./IconButton.svelte";

  let {
    title,
    leave,
    onleave = () => nav.back(),
    actions,
    children
  }: {
    title: string;
    leave?: "back" | "close";
    onleave?: () => void;
    actions?: Snippet;
    children: Snippet;
  } = $props();
</script>

<header class="sticky top-0 z-10 bg-surface">
  <div class={["mx-auto flex min-h-16 max-w-md items-center gap-1 pr-4", leave ? "pl-1" : "pl-4"]}>
    {#if leave}
      <IconButton icon={leave} label={leave === "back" ? "Back" : "Close"} onclick={() => onleave()} />
    {/if}
    <h1 tabindex="-1" class="min-w-0 flex-1 text-2xl font-bold wrap-break-word outline-none">{title}</h1>
    {@render actions?.()}
  </div>
</header>
<div class="mx-auto flex max-w-md flex-col gap-4 px-4 pb-4">
  {@render children()}
</div>
