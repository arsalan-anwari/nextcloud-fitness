<script lang="ts">
  import { tick } from "svelte";
  import { listenForBackButton } from "./lib/navigation/back";
  import { nav } from "./lib/navigation/nav.svelte";
  import TabBar from "./lib/ui/TabBar.svelte";
  import Explore from "./screens/Explore.svelte";
  import Home from "./screens/Home.svelte";
  import Plan from "./screens/Plan.svelte";

  const roots = { explore: Explore, home: Home, plan: Plan };
  const Root = $derived(roots[nav.tab]);

  listenForBackButton();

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
