<script lang="ts">
  import { onMount, tick } from "svelte";
  import { ACCOUNT_ERRORS, shortServer } from "../lib/account";
  import { currentAccount as account } from "../lib/currentAccount.svelte";
  import { nav } from "../lib/navigation/nav.svelte";
  import { restTimer } from "../lib/rest/timer.svelte";
  import SigningIn from "../lib/SigningIn.svelte";
  import Button from "../lib/ui/Button.svelte";
  import Card from "../lib/ui/Card.svelte";
  import ConfirmDialog from "../lib/ui/ConfirmDialog.svelte";
  import ListRow from "../lib/ui/ListRow.svelte";
  import Screen from "../lib/ui/Screen.svelte";
  import Switch from "../lib/ui/Switch.svelte";
  import Connect from "./Connect.svelte";
  import Credits from "./Credits.svelte";

  let heading: HTMLElement;
  let asking = $state(false);
  let signingOut = $state(false);

  onMount(account.load);

  async function keepFocus(action: () => Promise<void>) {
    await action();
    await tick();
    if (document.activeElement === document.body) heading?.focus();
  }

  async function signOut() {
    signingOut = true;
    await keepFocus(account.signOut);
    signingOut = false;
  }
</script>

<svelte:document onvisibilitychange={account.load} />

<Screen title="Settings" leave="back">
  <Card>
    <h2 bind:this={heading} tabindex="-1" class="font-semibold outline-none">Nextcloud</h2>
    <p role="alert" class="text-sm font-semibold empty:hidden">
      {account.failed ? ACCOUNT_ERRORS.storage : account.notice}
    </p>
    {#if account.status?.state === "signedIn"}
      <div class="wrap-anywhere">
        <p>{account.status.displayName}</p>
        <p class="text-ink-muted">{shortServer(account.status.server)}</p>
      </div>
      <Button secondary icon="signOut" disabled={signingOut} onclick={() => (asking = true)}>Sign out</Button>
    {:else if account.status?.state === "signingIn"}
      <SigningIn oncancel={() => keepFocus(account.cancel)} />
    {:else if account.status}
      <Button icon="cloud" onclick={() => nav.open(Connect, {})}>Connect</Button>
    {/if}
  </Card>
  <Card>
    <h2 class="font-semibold">Rest timer</h2>
    <Switch label="Sound" bind:checked={restTimer.sound} />
    <Switch label="Vibration" bind:checked={restTimer.vibration} />
  </Card>
  <Card>
    <ListRow onclick={() => nav.open(Credits, {})}>Credits and licences</ListRow>
  </Card>
</Screen>

<ConfirmDialog title="Sign out?" confirm="Sign out" onconfirm={signOut} bind:open={asking}>
  <p>Your measurements stay on this phone.</p>
</ConfirmDialog>
