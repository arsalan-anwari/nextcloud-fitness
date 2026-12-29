<script lang="ts">
  import type { ClassValue } from "svelte/elements";

  let {
    id,
    name,
    frames,
    still = false,
    class: className
  }: {
    id: string;
    name: string;
    /** Data URLs of a drawing that came with a plan */
    frames?: string[];
    still?: boolean;
    class?: ClassValue;
  } = $props();

  const all = $derived(frames ?? ["start", "end"].map((pose) => `/exercise-drawings/${id}/${pose}.svg`));
  const poses = $derived(still || all.length === 1 ? [all[0]] : [all[0], all[all.length - 1]]);
</script>

<div role="img" aria-label={name} class={className}>
  <div class="relative isolate aspect-square">
    {#each poses as pose}
      {const fading = $derived(poses.length > 1 && "fading")}
      {#if pose.startsWith("data:image/webp")}
        <img src={pose} alt="" class={["pose size-full object-contain", fading]} />
      {:else}
        <div class={["pose line-art", fading]} style:mask-image={`url("${pose}")`}></div>
      {/if}
    {/each}
  </div>
</div>

<style>
  .pose {
    position: absolute;
    inset: 0;
    /* adds the two opacities up, so lines both poses share do not dim halfway */
    mix-blend-mode: plus-lighter;
  }

  .line-art {
    background: currentColor;
    mask-size: 100% 100%;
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
