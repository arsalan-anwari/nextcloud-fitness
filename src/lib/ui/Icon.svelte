<script lang="ts" module>
  const paths = {
    back: "M19 12H5M12 19l-7-7 7-7",
    close: "M6 6l12 12M18 6L6 18",
    settings:
      "M4 7h10M18 7h2M4 17h2M10 17h10M14 7a2 2 0 1 0 4 0a2 2 0 1 0-4 0M6 17a2 2 0 1 0 4 0a2 2 0 1 0-4 0",
    minus: "M5 12h14",
    plus: "M5 12h14M12 5v14",
    up: "M12 19V5M5 12l7-7 7 7",
    down: "M12 5v14M5 12l7 7 7-7",
    expand: "M6 9l6 6 6-6",
    next: "M9 6l6 6-6 6",
    check: "M5 12l5 5 9-10",
    play: "M7 4l13 8-13 8z",
    search: "M4 11a7 7 0 1 0 14 0a7 7 0 1 0-14 0M16 16l4 4",
    explore: "M3 12a9 9 0 1 0 18 0a9 9 0 1 0-18 0M15.5 8.5l-2 5-5 2 2-5z",
    home: "M4 11l8-7 8 7v9h-5v-6H9v6H4z",
    plan: "M4 6h16v14H4zM4 10h16M8 3v4M16 3v4"
  };
  export type IconName = keyof typeof paths;
</script>

<script lang="ts">
  let { name }: { name: IconName } = $props();
</script>

<svg
  viewBox="0 0 24 24"
  aria-hidden="true"
  class="size-6 shrink-0 fill-none stroke-current stroke-2"
  stroke-linecap="round"
  stroke-linejoin="round"
>
  <path d={paths[name]} />
</svg>
