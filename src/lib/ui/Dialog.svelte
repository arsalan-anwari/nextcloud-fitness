<script lang="ts">
  import { Dialog } from "bits-ui";
  import type { Snippet } from "svelte";

  let {
    title,
    open = $bindable(),
    children
  }: { title: string; open: boolean; children: Snippet } = $props();
</script>

<Dialog.Root bind:open>
  <Dialog.Portal>
    <Dialog.Overlay class="fixed inset-0 z-20 bg-surface/80" />
    <Dialog.Content
      class="fixed top-1/2 left-1/2 z-20 flex max-h-[calc(100dvh-8rem)] w-[calc(100%-2rem)] max-w-sm -translate-1/2 flex-col gap-4 overflow-y-auto rounded-control border border-ink-muted bg-surface-raised p-6 outline-none"
    >
      <Dialog.Title class="text-xl font-bold">{title}</Dialog.Title>
      {@render children()}
    </Dialog.Content>
  </Dialog.Portal>
</Dialog.Root>
