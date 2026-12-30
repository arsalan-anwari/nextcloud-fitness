<script lang="ts">
  import { onMount } from "svelte";
  import LoadFailed from "../lib/LoadFailed.svelte";
  import Icon from "../lib/ui/Icon.svelte";
  import Screen from "../lib/ui/Screen.svelte";

  interface Text {
    names?: string[];
    text: string;
  }

  const CREDITS = [
    {
      title: "Exercise drawings",
      by: "© 2026 Bryl Lim, based on Everkinetic. Changed: fewer poses, simpler lines, app colours.",
      licence: "CC BY-SA 4.0",
      addresses: ["github.com/bryllim/workout-guide", "creativecommons.org/licenses/by-sa/4.0"],
      file: "cc-by-sa-4.0.txt"
    },
    {
      title: "Body map",
      by: "react-native-body-highlighter",
      licence: "MIT",
      addresses: ["github.com/HichamELBSI/react-native-body-highlighter"],
      file: "react-native-body-highlighter.txt"
    },
    {
      title: "Exercise texts",
      by: "Partly based on free-exercise-db",
      licence: "Unlicense",
      addresses: ["github.com/yuhonas/free-exercise-db"]
    },
    {
      title: "Exercise videos",
      by: "The channel named next to each video",
      licence: "Played by YouTube",
      addresses: ["youtube.com"]
    },
    {
      title: "Plan library",
      by: "The author named under each plan",
      licence: "CC BY-SA 4.0",
      addresses: ["huggingface.co/datasets/arsalan-anwari/fitness-plans", "creativecommons.org/licenses/by-sa/4.0"],
      file: "cc-by-sa-4.0.txt"
    },
    { title: "Icons", by: "Lucide", licence: "ISC and MIT", addresses: ["lucide.dev"], file: "lucide.txt" }
  ];

  let texts = $state.raw<Record<string, string>>({});
  let libraries = $state.raw<{ licence: string; entries: Text[] }[]>([]);
  let failed = $state(false);

  async function load() {
    try {
      const files = CREDITS.flatMap(({ file }) => file ?? []);
      const loaded = await Promise.all(files.map(async (file) => [file, await (await fetch(`/licenses/${file}`)).text()]));
      texts = Object.fromEntries(loaded);
      libraries = await (await fetch("/licenses.json")).json();
      failed = false;
    } catch (error) {
      console.error(error);
      failed = true;
    }
  }

  /** Licence texts are wrapped for wide screens */
  const unwrap = (text: string) => text.replaceAll(/(?<=\S.{50,})\n[ \t]*(?=[\w"'(])/g, " ");

  onMount(load);
</script>

{#snippet licence(name: string, texts: Text[])}
  <details class="group">
    <summary class="flex min-h-12 items-center justify-between gap-3 rounded-control">
      {name}
      <span class="group-open:rotate-180"><Icon name="expand" /></span>
    </summary>
    <div class="flex flex-col gap-4 pb-4 text-sm wrap-anywhere">
      {#each texts as { names, text }}
        <div class="flex flex-col gap-2">
          {#if names}<p class="font-semibold">{names.join(", ")}</p>{/if}
          {#if text}<p class="whitespace-pre-line text-ink-muted">{unwrap(text)}</p>{/if}
        </div>
      {/each}
    </div>
  </details>
{/snippet}

<Screen title="Credits and licences" leave="back">
  <p>This app gives general information, not medical advice.</p>
  {#each CREDITS as { title, by, licence: name, addresses, file } (title)}
    <section>
      <h2 class="text-lg font-bold">{title}</h2>
      <p>{by}</p>
      {#each addresses as address}<p class="text-sm wrap-anywhere text-ink-muted">{address}</p>{/each}
      {#if file && texts[file]}
        {@render licence(name, [{ text: texts[file] }])}
      {:else}
        <p class="flex min-h-12 items-center">{name}</p>
      {/if}
    </section>
  {/each}
  {#if failed}
    <LoadFailed what="licences" retry={load} />
  {:else if libraries.length}
    <section>
      <h2 class="text-lg font-bold">Libraries</h2>
      {#each libraries as { licence: name, entries } (name)}
        {@render licence(name, entries)}
      {/each}
    </section>
  {/if}
</Screen>
