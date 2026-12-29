<script lang="ts">
  import type { ClassValue } from "svelte/elements";
  import { AREAS, ARTWORK, type Area, type Side } from "./artwork";

  interface Props {
    side: Side;
    selected: readonly Area[];
    secondary?: readonly Area[];
    onselect: (area: Area) => void;
    class?: ClassValue;
  }

  let { side, selected, secondary = [], onselect, class: className = "w-full" }: Props = $props();

  const art = $derived(ARTWORK[side]);

  function onkeydown(event: KeyboardEvent, area: Area) {
    if (event.key !== "Enter" && event.key !== " ") return;
    event.preventDefault();
    if (!event.repeat) onselect(area);
  }
</script>

<svg viewBox={art.viewBox} role="group" aria-label="Body, {side}" class={className}>
  <path d={art.outline} class="fill-surface-raised stroke-ink-muted stroke-2" />
  <path d={art.rest} class="fill-[color-mix(in_oklab,var(--ink-muted)_20%,var(--surface-raised))]" />
  {#each AREAS as area (area)}
    {#if art.muscles[area]}
      <path
        d={art.muscles[area]}
        role="button"
        tabindex="0"
        aria-label={area}
        aria-pressed={selected.includes(area)}
        class={[
          "cursor-pointer stroke-transparent stroke-12 outline-none focus-visible:stroke-ink focus-visible:stroke-6",
          selected.includes(area)
            ? "fill-accent"
            : secondary.includes(area)
              ? "fill-accent/45"
              : "fill-ink-muted/45"
        ]}
        onclick={() => onselect(area)}
        onkeydown={(event) => onkeydown(event, area)}
      />
    {/if}
  {/each}
</svg>
