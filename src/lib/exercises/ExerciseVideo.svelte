<script lang="ts">
  import { onDestroy, tick, type Snippet } from "svelte";
  import Button from "../ui/Button.svelte";
  import Icon from "../ui/Icon.svelte";
  import IconButton from "../ui/IconButton.svelte";
  import { PLAYER, playerUrl, QUESTIONS, readError, watchUrl } from "./player";

  let {
    id,
    name,
    channel = "YouTube",
    children
  }: { id: string; name: string; channel?: string; children: Snippet } = $props();

  let playing = $state(false);
  let answered = $state(false);
  let fullScreen = $state(false);
  let problem = $state("");
  let dialog = $state<HTMLDialogElement>();
  let frame = $state<HTMLIFrameElement>();
  let controls: HTMLElement;
  let asking: ReturnType<typeof setInterval> | undefined;
  let limit: ReturnType<typeof setTimeout> | undefined;

  onDestroy(stopWaiting);

  function stopWaiting() {
    clearInterval(asking);
    clearTimeout(limit);
  }

  function waitAtMost(seconds: number) {
    clearTimeout(limit);
    limit = setTimeout(() => stop("YouTube can't be reached."), seconds * 1000);
  }

  async function start() {
    if (!navigator.onLine) {
      problem = "YouTube can't be reached.";
      return;
    }
    problem = "";
    answered = false;
    playing = true;
    waitAtMost(20);
    await tick();
    dialog?.scrollIntoView({ block: "nearest" });
  }

  function stop(reason = "") {
    stopWaiting();
    playing = false;
    fullScreen = false;
    problem = reason;
  }

  // An iframe also loads when there is no connection, so only an answer proves that the player is there.
  function ask() {
    if (answered) return;
    const send = () => QUESTIONS.forEach((question) => frame?.contentWindow?.postMessage(question, PLAYER));
    clearInterval(asking);
    asking = setInterval(send, 250);
    send();
    waitAtMost(5);
  }

  function listen({ source, origin, data }: MessageEvent) {
    if (!playing || origin !== PLAYER || source !== frame?.contentWindow) return;
    stopWaiting();
    answered = true;
    const error = readError(data);
    if (error !== undefined) stop(`This video can't play here (${error}).`);
  }

  async function setFullScreen(on: boolean) {
    if (!dialog) return;
    fullScreen = on;
    await tick();
    dialog.close();
    if (on) dialog.showModal();
    else dialog.open = true;
    (on ? dialog : controls).querySelector<HTMLElement>("[data-full-screen]")?.focus();
  }

  function goBack(event: KeyboardEvent) {
    if (event.key !== "Escape" || event.defaultPrevented || !playing) return;
    event.preventDefault();
    if (fullScreen) setFullScreen(false);
    else stop();
  }
</script>

<svelte:window onmessage={listen} />
<svelte:document
  onkeydown={goBack}
  onvisibilitychange={() => document.visibilityState !== "visible" && playing && stop()}
/>

{#if playing}
  <dialog
    bind:this={dialog}
    open
    aria-label="Video"
    class={fullScreen
      ? "m-0 h-dvh max-h-none w-screen max-w-none bg-black pt-[env(safe-area-inset-top)] pr-[env(safe-area-inset-right)] pb-[env(safe-area-inset-bottom)] pl-[env(safe-area-inset-left)] text-white"
      : "static w-full bg-transparent text-ink"}
  >
    <div class={fullScreen ? "@container-size size-full" : ""}>
      <!-- Turned on its side when the phone is upright, so it also fills the screen with rotation locked -->
      <div
        class={fullScreen
          ? "flex landscape:size-full portrait:h-[100cqw] portrait:w-[100cqh] portrait:origin-top-left portrait:translate-x-[100cqw] portrait:rotate-90"
          : ""}
      >
        {#if fullScreen}
          <IconButton icon="leaveFullScreen" label="Leave full screen" data-full-screen onclick={() => setFullScreen(false)} />
        {/if}
        <div
          class={[
            "relative grid min-h-[200px] place-items-center bg-black text-white",
            fullScreen ? "min-w-0 flex-1" : "aspect-video w-full"
          ]}
        >
          {#if !answered}
            <span role="status" aria-label="Loading" class="motion-safe:animate-spin"><Icon name="sync" /></span>
          {/if}
          <iframe
            bind:this={frame}
            title={`Video: ${name}`}
            src={playerUrl(id, location.origin)}
            allow="autoplay; encrypted-media"
            referrerpolicy="strict-origin-when-cross-origin"
            class={["absolute inset-0 size-full", !answered && "opacity-0"]}
            onload={ask}
          ></iframe>
        </div>
      </div>
    </div>
  </dialog>
{:else}
  {@render children()}
{/if}
<div bind:this={controls} class="flex flex-wrap items-center gap-2">
  <Button secondary icon={playing ? "close" : "play"} class="px-4!" onclick={() => (playing ? stop() : start())}>
    {playing ? "Stop" : "Video"}
  </Button>
  {#if playing}
    <IconButton icon="fullScreen" label="Full screen" data-full-screen onclick={() => setFullScreen(true)} />
  {/if}
  <p class="min-w-0 flex-1 basis-24 text-sm wrap-break-word text-ink-muted">{channel}</p>
  <a
    href={watchUrl(id)}
    target="_blank"
    aria-label="Open in YouTube"
    class="grid size-12 shrink-0 place-items-center rounded-control active:bg-surface-raised"
  >
    <Icon name="browser" />
  </a>
</div>
<p role="alert" class="font-semibold empty:hidden">{problem}</p>
