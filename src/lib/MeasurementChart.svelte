<script lang="ts" module>
  export const RANGES = [
    { value: "month", label: "Month", days: 30, text: "last month" },
    { value: "quarter", label: "3 months", days: 91, text: "last 3 months" },
    { value: "year", label: "Year", days: 365, text: "last year" },
    { value: "all", label: "All", days: Infinity, text: "all entries" }
  ];
</script>

<script lang="ts">
  import { DAY, nearest, splitAtGaps, ticks, trend } from "./chart";
  import { formatDate, formatValue } from "./format";
  import type { Entry } from "./history.svelte";
  import { METRICS, type Metric } from "./measurements";

  let { metric, entries, range }: { metric: Metric; entries: Entry[]; range: string } = $props();

  let touched = $state.raw<Entry | null>(null);

  const label = $derived(METRICS[metric].label);
  const { days, text: rangeText } = $derived(RANGES.find(({ value }) => value === range)!);
  const end = $derived(Math.max(Date.now(), entries.at(-1)?.time ?? 0));
  const start = $derived(days === Infinity ? Math.min(entries[0]?.time, end - 7 * DAY) : end - days * DAY);
  const smooth = $derived(trend(entries));
  const visible = $derived(entries.filter(({ time }) => time >= start));
  const visibleTrend = $derived(smooth.filter(({ time }) => time >= start));
  const selected = $derived(touched && visible.includes(touched) ? touched : null);
  const current = $derived(selected ?? visible.at(-1));
  const levels = $derived(visible.length > 0 ? ticks(visible.map(({ value }) => value)) : [0, 1]);

  const x = (time: number) => (100 * (time - start)) / (end - start);
  const y = (value: number) => (100 * (levels.at(-1)! - value)) / (levels.at(-1)! - levels[0]);

  const dots = $derived(visible.map(({ time, value }) => `M${x(time)} ${y(value)}h0`).join(""));
  const line = $derived(
    splitAtGaps(visibleTrend)
      .map((part) => "M" + part.map(({ time, value }) => `${x(time)} ${y(value)}`).join("L"))
      .join("")
  );
  const axisDate: Intl.DateTimeFormatOptions = $derived(
    end - start > 100 * DAY ? { month: "short", year: "numeric" } : { day: "numeric", month: "short" }
  );

  const describe = ({ time, value }: Entry) => `${formatValue(metric, value)} on ${formatDate(time)}`;
  const summary = $derived.by(() => {
    if (visible.length < 2) return `${label}, ${rangeText}: ${visible.map(describe)}.`;
    const values = visible.map(({ value }) => value);
    return (
      `${label}, ${rangeText}: ${visible.length} entries, from ${describe(visible[0])} ` +
      `to ${describe(visible.at(-1)!)}. Lowest ${formatValue(metric, Math.min(...values))}, ` +
      `highest ${formatValue(metric, Math.max(...values))}.`
    );
  });

  function touch(event: PointerEvent & { currentTarget: HTMLElement }) {
    const box = event.currentTarget.getBoundingClientRect();
    touched = nearest(visible, start + ((event.clientX - box.left) / box.width) * (end - start));
  }

  function press(event: KeyboardEvent) {
    const last = visible.length - 1;
    const index = visible.indexOf(current!);
    const next = {
      ArrowLeft: index - 1,
      ArrowDown: index - 1,
      ArrowRight: index + 1,
      ArrowUp: index + 1,
      Home: 0,
      End: last
    }[event.key];
    if (next === undefined) return;
    event.preventDefault();
    touched = visible[Math.min(last, Math.max(0, next))];
  }
</script>

{#if current}
  <div class="flex flex-col gap-2">
    <p class="sr-only">{summary}</p>
    <p aria-hidden="true">
      <span class="text-xl font-bold">{formatValue(metric, current.value)}</span>
      <span class="text-ink-muted">{formatDate(current.time)}</span>
    </p>
    <div class="grid grid-cols-[1fr_5ch] gap-2 text-sm text-ink-muted">
      <div class="relative h-44">
        <svg
          viewBox="0 0 100 100"
          preserveAspectRatio="none"
          aria-hidden="true"
          class="absolute inset-0 size-full overflow-visible fill-none [&>path]:[vector-effect:non-scaling-stroke]"
          stroke-linecap="round"
          stroke-linejoin="round"
        >
          <path d={levels.map((level) => `M0 ${y(level)}H100`).join("")} class="stroke-ink-muted/25 stroke-1" />
          <path d={dots} class={["stroke-ink-muted/60", visible.length > 60 ? "stroke-3" : "stroke-8"]} />
          <path d={line} class="stroke-accent stroke-2" />
          {#if selected}
            <path d="M{x(selected.time)} 0V100" class="stroke-ink stroke-1" />
            <path d="M{x(selected.time)} {y(selected.value)}h0" class="stroke-surface stroke-16" />
            <path d="M{x(selected.time)} {y(selected.value)}h0" class="stroke-ink stroke-12" />
          {/if}
        </svg>
        <div
          role="slider"
          tabindex="0"
          aria-label="{label} by date"
          aria-valuemin={1}
          aria-valuemax={visible.length}
          aria-valuenow={visible.indexOf(current) + 1}
          aria-valuetext="{formatValue(metric, current.value)}, {formatDate(current.time)}"
          onpointerdown={touch}
          onpointermove={touch}
          onkeydown={press}
          class="absolute inset-0 touch-pan-y rounded-control outline-offset-8"
        ></div>
      </div>
      <div aria-hidden="true" class="relative tabular-nums">
        {#each levels as level (level)}
          <span class="absolute right-0 -translate-y-1/2" style:top="{y(level)}%">
            {new Intl.NumberFormat().format(level)}
          </span>
        {/each}
      </div>
      <div aria-hidden="true" class="flex justify-between">
        {#each [start, (start + end) / 2, end] as time (time)}
          <span>{formatDate(time, axisDate)}</span>
        {/each}
      </div>
    </div>
    <div aria-hidden="true" class="flex gap-4 text-sm text-ink-muted">
      <span class="flex items-center gap-2"><span class="size-2 rounded-full bg-ink-muted/60"></span>Entry</span>
      <span class="flex items-center gap-2"><span class="h-0.5 w-4 rounded-full bg-accent"></span>Trend</span>
    </div>
  </div>
{:else}
  <p class="text-ink-muted">
    {entries.length > 0 ? `No ${label.toLowerCase()} entries in the ${rangeText}.` : `No ${label.toLowerCase()} entries yet.`}
  </p>
{/if}
