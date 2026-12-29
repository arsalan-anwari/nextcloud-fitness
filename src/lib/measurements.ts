import { invoke } from "@tauri-apps/api/core";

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

export const addMeasurement = (entry: Omit<Measurement, "id">) =>
  invoke<string>("add_measurement", { ...entry });

export const editMeasurement = ({ id, value, measuredAt }: Omit<Measurement, "metric">) =>
  invoke<void>("edit_measurement", { id, value, measuredAt });

export const deleteMeasurement = (id: string) => invoke<void>("delete_measurement", { id });

export const listMeasurements = () => invoke<Measurement[]>("list_measurements");
