<script lang="ts">
  import { isTauri } from "@tauri-apps/api/core";
  import { onMount, tick, untrack } from "svelte";
  import { shortServer } from "./lib/account";
  import { currentAccount } from "./lib/currentAccount.svelte";
  import { currentGoal } from "./lib/currentGoal.svelte";
  import { currentSync } from "./lib/currentSync.svelte";
  import { updateExercises } from "./lib/exercises/exercises";
  import { history } from "./lib/history.svelte";
  import { listenForBackButton } from "./lib/navigation/back";
  import { nav } from "./lib/navigation/nav.svelte";
  import { onGoalChanged, onMeasurementsChanged, onWorkoutsChanged } from "./lib/sync";
  import ConfirmDialog from "./lib/ui/ConfirmDialog.svelte";
  import TabBar from "./lib/ui/TabBar.svelte";
  import Explore from "./screens/Explore.svelte";
  import Home from "./screens/Home.svelte";
  import Plan from "./screens/Plan.svelte";

  const roots = { explore: Explore, home: Home, plan: Plan };
  const Root = $derived(roots[nav.tab]);

  const account = $derived(
    currentAccount.status?.state === "signedIn" && !currentAccount.signingOut
      ? `${currentAccount.status.server} ${currentAccount.status.userId}`
      : null
  );

  listenForBackButton();
  if (isTauri()) {
    onMeasurementsChanged(history.load).catch(console.error);
    onWorkoutsChanged(() => currentSync.workoutsVersion++).catch(console.error);
    onGoalChanged(currentGoal.load).catch(console.error);
    updateExercises().catch(console.error);
  }

  onMount(currentAccount.load);

  $effect(() => {
    const current = account;
    untrack(() => currentSync.follow(current));
  });

  async function showOrHide() {
    if (document.visibilityState !== "visible") return currentSync.hurry();
    history.load();
    currentGoal.load();
    currentSync.workoutsVersion++;
    await currentAccount.load();
    currentSync.sync();
  }

  let main: HTMLElement;
  const shown = new WeakSet<object>();

  function moveFocus(node: HTMLElement, screen: object) {
    if (shown.has(screen)) return;
    shown.add(screen);
    const opener = document.activeElement as HTMLElement | null;
    node.querySelector("h1")?.focus();
    return async () => {
      await tick();
      if (document.activeElement === document.body) opener?.focus();
      if (document.activeElement === document.body) main.querySelector<HTMLElement>(":scope > :not([hidden]) h1")?.focus();
    };
  }
</script>

<svelte:window ononline={() => currentSync.soon()} />
<svelte:document onvisibilitychange={showOrHide} />

<div
  class="flex h-dvh flex-col pt-[env(safe-area-inset-top)] pr-[env(safe-area-inset-right)] pb-[env(safe-area-inset-bottom)] pl-[env(safe-area-inset-left)]"
>
  <main bind:this={main} class="min-h-0 flex-1">
    {#key nav.tab}
      <div hidden={nav.stack.length > 0} class="h-full overflow-y-auto">
        <Root />
      </div>
      {#each nav.stack as screen, index (screen)}
        <div
          hidden={index < nav.stack.length - 1}
          class="h-full overflow-y-auto"
          {@attach (node) => moveFocus(node, screen)}
        >
          <screen.component {...screen.props} />
        </div>
      {/each}
    {/key}
  </main>
  {#if nav.tabBarVisible}
    <TabBar />
  {/if}
</div>

<ConfirmDialog
  title="Sync with this account?"
  confirm="Sync"
  cancel="Sign out"
  onconfirm={currentSync.accept}
  bind:open={() => currentSync.other !== null, (open) => void (!open && currentSync.other && currentAccount.signOut())}
>
  {#if currentSync.other}
    <p class="wrap-anywhere">
      This phone has data from {currentSync.other.userId} on {shortServer(currentSync.other.server)}. Syncing copies it to
      the account you use now.
    </p>
  {/if}
</ConfirmDialog>
