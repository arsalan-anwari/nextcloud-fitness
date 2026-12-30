<script lang="ts">
  import { nav, type Tab } from "../navigation/nav.svelte";
  import Icon from "./Icon.svelte";

  const tabs: { id: Tab; label: string }[] = [
    { id: "explore", label: "Explore" },
    { id: "home", label: "Home" },
    { id: "plan", label: "Plan" }
  ];
</script>

<nav aria-label="Main" class="border-t border-ink-muted/30">
  <div class="mx-auto flex max-w-md">
    {#each tabs as { id, label } (id)}
      <button
        type="button"
        aria-current={nav.tab === id ? "page" : undefined}
        onclick={() => nav.select(id)}
        class="group flex min-h-16 min-w-0 flex-1 flex-col items-center justify-center gap-1 rounded-control text-sm text-ink-muted -outline-offset-3 aria-[current=page]:font-semibold aria-[current=page]:text-ink"
      >
        <span
          class="flex w-16 max-w-full justify-center rounded-full py-0.5 group-aria-[current=page]:bg-accent group-aria-[current=page]:text-on-accent"
        >
          <Icon name={id} />
        </span>
        {label}
      </button>
    {/each}
  </div>
</nav>
