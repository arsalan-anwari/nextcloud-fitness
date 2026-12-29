<script lang="ts">
  import type { Snippet } from "svelte";
  import Button from "./Button.svelte";
  import Dialog from "./Dialog.svelte";

  let {
    title,
    confirm,
    cancel = "Cancel",
    onconfirm,
    open = $bindable(),
    children
  }: {
    title: string;
    confirm: string;
    cancel?: string;
    onconfirm: () => void;
    open: boolean;
    children: Snippet;
  } = $props();

  function accept() {
    onconfirm();
    open = false;
  }
</script>

<Dialog {title} bind:open>
  {@render children()}
  <div class="flex flex-col gap-2">
    <Button secondary onclick={() => (open = false)}>{cancel}</Button>
    <Button onclick={accept}>{confirm}</Button>
  </div>
</Dialog>
