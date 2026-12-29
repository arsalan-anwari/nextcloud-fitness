<script lang="ts">
  import Button from "../ui/Button.svelte";
  import Card from "../ui/Card.svelte";
  import { formatRest, restTimer } from "./timer.svelte";
</script>

{#if restTimer.secondsLeft > 0}
  <Card>
    <p class="text-center text-ink-muted">Rest</p>
    <p role="timer" aria-label="Rest time left" class="text-center text-4xl font-bold tabular-nums">
      {formatRest(restTimer.secondsLeft)}
    </p>
    <div class="flex gap-2">
      <Button secondary class="flex-1" onclick={() => restTimer.addTime()}>+15 s</Button>
      <Button secondary class="flex-1" onclick={() => restTimer.skip()}>Skip</Button>
    </div>
  </Card>
{/if}
