import { METRICS, type Metric } from "./measurements";

export const formatValue = (metric: Metric, value: number, options?: Intl.NumberFormatOptions) =>
  new Intl.NumberFormat(undefined, {
    style: "unit",
    unit: METRICS[metric].unit,
    maximumFractionDigits: 1,
    ...options
  }).format(value);

export const formatDate = (
  time: number,
  options: Intl.DateTimeFormatOptions = { dateStyle: "medium" }
) => new Intl.DateTimeFormat(undefined, options).format(time);
