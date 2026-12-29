import { invoke } from "@tauri-apps/api/core";
import { currentSync } from "./currentSync.svelte";

export type Metric =
  | "weight"
  | "waist"
  | "hips"
  | "chest"
  | "upper_arm"
  | "thigh"
  | "neck"
  | "body_fat";

export interface Measurement {
  id: string;
  metric: Metric;
  value: number;
  /** RFC 3339 with the UTC offset, such as 2026-12-29T08:00:00+01:00 */
  measuredAt: string;
}

/** In the order they are shown. The ranges match check_value in measurements.rs. */
export const METRICS: Record<Metric, { label: string; unit: string; min: number; max: number }> = {
  weight: { label: "Weight", unit: "kilogram", min: 20, max: 500 },
  waist: { label: "Waist", unit: "centimeter", min: 30, max: 300 },
  hips: { label: "Hips", unit: "centimeter", min: 30, max: 300 },
  chest: { label: "Chest", unit: "centimeter", min: 30, max: 300 },
  upper_arm: { label: "Upper arm", unit: "centimeter", min: 10, max: 100 },
  thigh: { label: "Thigh", unit: "centimeter", min: 20, max: 150 },
  neck: { label: "Neck", unit: "centimeter", min: 15, max: 100 },
  body_fat: { label: "Body fat", unit: "percent", min: 2, max: 80 }
};

export const METRIC_NAMES = Object.keys(METRICS) as Metric[];

/** A missing metric was not touched, null means the field was cleared or is not valid */
export type TypedValues = Partial<Record<Metric, number | null>>;

/** The last weight is only a starting point: next to other values it needs the user's own choice */
export function entriesToSave(
  typed: TypedValues,
  lastWeight: number | undefined,
  weightChoice: boolean | null
) {
  const entries = METRIC_NAMES.flatMap((metric) => {
    const value = typed[metric];
    return value == null ? [] : [{ metric, value }];
  });
  if (typed.weight === undefined && lastWeight !== undefined && (weightChoice ?? entries.length === 0)) {
    return [{ metric: "weight" as Metric, value: lastWeight }, ...entries];
  }
  return entries.filter(({ metric }) => metric !== "weight" || weightChoice !== false);
}

async function change<T>(command: string, args: Record<string, unknown>) {
  const result = await invoke<T>(command, args);
  currentSync.soon();
  return result;
}

export const addMeasurement = (entry: Omit<Measurement, "id">) =>
  change<string>("add_measurement", { ...entry });

export const editMeasurement = ({ id, value, measuredAt }: Omit<Measurement, "metric">) =>
  change<void>("edit_measurement", { id, value, measuredAt });

export const deleteMeasurement = (id: string) => change<void>("delete_measurement", { id });

export const listMeasurements = () => invoke<Measurement[]>("list_measurements");
