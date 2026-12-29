<script lang="ts">
  import { onMount, tick } from "svelte";
  import { ACCOUNT_ERRORS, shortServer } from "../lib/account";
  import { currentAccount as account } from "../lib/currentAccount.svelte";
  import { currentSync as sync } from "../lib/currentSync.svelte";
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
  let asked = $state(false);
  let announcement = $state("");

  onMount(account.load);

  async function keepFocus(action: () => Promise<void>) {
    await action();
    await tick();
    if (document.activeElement === document.body) heading?.focus();
  }

  function syncNow() {
    if (sync.running || account.signingOut) return;
    announcement = "";
    asked = true;
    sync.sync();
  }

  $effect(() => {
    if (!asked || sync.running) return;
    asked = false;
    if (sync.last) announcement = [sync.problem, sync.text].filter(Boolean).join(". ");
  });

  function connectAgain(server: string) {
    account.server = shortServer(server);
    return keepFocus(async () => void account.connect());
  }
</script>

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
      <div class="text-sm">
        {#if sync.error === "signedOut" && account.problem}
          <p role="alert" class="font-semibold">{account.problem}</p>
        {:else}
          <p class={["empty:hidden", sync.needsUser ? "font-semibold" : "text-ink-muted"]}>{sync.problem}</p>
        {/if}
        <p class="text-ink-muted empty:hidden">{account.signingOut ? "Signing out..." : sync.text}</p>
        <p class="text-ink-muted empty:hidden">{sync.skipped}</p>
      </div>
      <div class="flex flex-wrap gap-2 *:flex-1 *:basis-32 *:px-3">
        {#if sync.error === "signedOut"}
          {const { server } = account.status}
          <Button icon="cloud" onclick={() => connectAgain(server)}>Connect</Button>
        {:else}
          <Button
            icon="sync"
            aria-disabled={sync.running || account.signingOut}
            class="aria-disabled:opacity-50"
            onclick={syncNow}>Sync now</Button
          >
        {/if}
        <Button secondary icon="signOut" disabled={account.signingOut} onclick={() => (asking = true)}>Sign out</Button>
      </div>
    {:else if account.status?.state === "signingIn"}
      <SigningIn oncancel={() => keepFocus(account.cancel)} />
    {:else if account.status}
      <Button icon="cloud" onclick={() => nav.open(Connect, {})}>Connect</Button>
    {/if}
    <p role="status" class="sr-only">{announcement}</p>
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

<ConfirmDialog title="Sign out?" confirm="Sign out" onconfirm={() => keepFocus(account.signOut)} bind:open={asking}>
  <p>Your measurements stay on this phone.</p>
</ConfirmDialog>
