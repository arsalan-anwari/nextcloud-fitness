import { Loaded } from "./loaded.svelte";
import { listMeasurements, type Measurement, type Metric } from "./measurements";

export type Entry = Measurement & { time: number };

/** One copy for all screens, because a screen below another one stays mounted */
class History {
  #all = new Loaded(listMeasurements);

  /** Oldest first, null until the first load */
  readonly entries = $derived.by(() => {
    if (!this.#all.value) return null;
    const entries: Partial<Record<Metric, Entry[]>> = {};
    for (const measurement of this.#all.value.toReversed()) {
      (entries[measurement.metric] ??= []).push({
        ...measurement,
        time: Date.parse(measurement.measuredAt)
      });
    }
    return entries;
  });

  get failed() {
    return this.#all.failed;
  }

  load = this.#all.load;
}

export const history = new History();
