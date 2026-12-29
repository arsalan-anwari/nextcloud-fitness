<script lang="ts">
  import { onDestroy, tick } from "svelte";
  import { currentAccount as account } from "../lib/currentAccount.svelte";
  import { nav } from "../lib/navigation/nav.svelte";
  import SigningIn from "../lib/SigningIn.svelte";
  import Button from "../lib/ui/Button.svelte";
  import Screen from "../lib/ui/Screen.svelte";

  const id = $props.id();
  const tab = nav.tab;
  const phase = $derived(account.status?.state);
  let waited = false;

  $effect(() => {
    if (phase === "signedIn") nav.back();
  });

  // Another tab also closes this screen, but only until the user comes back.
  onDestroy(async () => {
    // Until the update is done, Svelte still gives the old tab here.
    await tick();
    if (nav.tab !== tab) return;
    account.problem = "";
    if (account.status?.state === "signingIn") account.cancel();
  });

  function connect(event: SubmitEvent) {
    event.preventDefault();
    account.connect();
  }

  function focusWaiting(node: HTMLElement) {
    waited = true;
    node.focus();
  }

  function focusField(node: HTMLElement) {
    if (waited) node.focus();
  }
</script>

<Screen title="Connect Nextcloud" leave="back">
  {#if phase === "signingIn"}
    <SigningIn tabindex={-1} oncancel={account.cancel} {@attach focusWaiting} />
  {:else if phase !== "signedIn"}
    <form onsubmit={connect} class="flex flex-col gap-4">
      <div class="flex flex-col gap-1">
        <label for={id} class="pb-1">Server address</label>
        <input
          {id}
          type="text"
          inputmode="url"
          enterkeyhint="go"
          autocomplete="off"
          autocapitalize="none"
          autocorrect="off"
          spellcheck="false"
          placeholder="cloud.example.com"
          aria-invalid={account.problem !== ""}
          aria-describedby="{id}-error"
          bind:value={account.server}
          class="field"
          {@attach focusField}
        />
        <p id="{id}-error" role="alert" class="min-h-5 text-sm font-semibold">{account.problem}</p>
      </div>
      <Button type="submit" icon="browser">Open browser</Button>
    </form>
  {/if}
</Screen>
