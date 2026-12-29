<script lang="ts">
  import Button from "./ui/Button.svelte";

  let { what, retry }: { what: string; retry: () => void } = $props();
</script>

<div role="alert" class="flex flex-col gap-2">
  <p>Your {what} could not be loaded.</p>
  <Button secondary onclick={retry}>Try again</Button>
</div>
