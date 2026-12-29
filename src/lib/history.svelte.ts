import { listMeasurements, type Measurement, type Metric } from "./measurements";

export type Entry = Measurement & { time: number };

/** One copy for all screens, because a screen below another one stays mounted */
class History {
  #all = $state.raw<Measurement[] | null>(null);
  failed = $state(false);
  #started = 0;
  #shown = 0;

  /** Oldest first, null until the first load */
  readonly entries = $derived.by(() => {
    if (!this.#all) return null;
    const entries: Partial<Record<Metric, Entry[]>> = {};
    for (const measurement of this.#all.toReversed()) {
      (entries[measurement.metric] ??= []).push({
        ...measurement,
        time: Date.parse(measurement.measuredAt)
      });
    }
    return entries;
  });

  load = async () => {
    const load = ++this.#started;
    try {
      const all = await listMeasurements();
      if (load < this.#shown) return;
      this.#shown = load;
      this.#all = all;
      this.failed = false;
    } catch (error) {
      console.error(error);
      if (load > this.#shown) this.failed = true;
    }
  };
}

export const history = new History();
