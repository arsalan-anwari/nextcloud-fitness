<script lang="ts">
  import { fetchCatalog } from "./lib/plans/catalog";
  import Button from "./lib/ui/Button.svelte";

  let status = $state("");
  let busy = $state(false);

  async function check() {
    busy = true;
    try {
      const plans = await fetchCatalog();
      status = `Found: ${plans.map((plan) => plan.title).join(", ") || "no plans"}`;
    } catch {
      status = "Could not reach the plan library.";
    } finally {
      busy = false;
    }
  }
</script>

<main
  class="mx-auto flex min-h-dvh max-w-md flex-col justify-center gap-6 px-6 pt-[env(safe-area-inset-top)] pb-[env(safe-area-inset-bottom)]"
>
  <h1 class="text-3xl font-bold">Nextcloud Fitness</h1>
  <p class="text-ink-muted">Development build. The app itself is still being built.</p>
  <Button onclick={check} disabled={busy}>Check plan library</Button>
  <p role="status" class="min-h-6 text-ink-muted">{status}</p>
</main>
