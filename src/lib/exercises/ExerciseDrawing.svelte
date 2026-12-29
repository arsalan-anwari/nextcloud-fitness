<script lang="ts">
  import type { ClassValue } from "svelte/elements";

  let {
    id,
    name,
    still = false,
    class: className
  }: { id: string; name: string; still?: boolean; class?: ClassValue } = $props();
</script>

<div role="img" aria-label={name} class={className}>
  <div class="relative isolate aspect-square">
    {#each still ? ["start"] : ["start", "end"] as pose (pose)}
      <div class={["pose", !still && "fading"]} style:mask-image={`url("/exercise-drawings/${id}/${pose}.svg")`}></div>
    {/each}
  </div>
</div>

<style>
  .pose {
    position: absolute;
    inset: 0;
    background: currentColor;
    mask-size: 100% 100%;
    /* adds the two opacities up, so lines both poses share do not dim halfway */
    mix-blend-mode: plus-lighter;
  }

  .fading:last-child {
    opacity: 0;
  }

  @media (prefers-reduced-motion: no-preference) {
    .fading {
      animation: fade 4s ease-in-out infinite;
    }

    .fading:last-child {
      animation-delay: -2s;
    }
  }

  @keyframes fade {
    0%,
    30%,
    100% {
      opacity: 1;
    }
    50%,
    80% {
      opacity: 0;
    }
  }
</style>
