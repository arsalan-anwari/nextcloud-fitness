<script lang="ts">
  import { nav } from "../lib/navigation/nav.svelte";
  import { restTimer } from "../lib/rest/timer.svelte";
  import Card from "../lib/ui/Card.svelte";
  import ListRow from "../lib/ui/ListRow.svelte";
  import Screen from "../lib/ui/Screen.svelte";
  import Switch from "../lib/ui/Switch.svelte";
  import Credits from "./Credits.svelte";
</script>

<Screen title="Settings" leave="back">
  <Card>
    <h2 class="font-semibold">Rest timer</h2>
    <Switch label="Sound" bind:checked={restTimer.sound} />
    <Switch label="Vibration" bind:checked={restTimer.vibration} />
  </Card>
  <Card>
    <ListRow onclick={() => nav.open(Credits, {})}>Credits and licences</ListRow>
  </Card>
</Screen>
