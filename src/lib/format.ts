import { DAY } from "./chart";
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

/** In English like the text around it, such as "just now", "5 minutes ago" or "yesterday" */
export function formatAgo(time: number, now = Date.now()) {
  const ago = new Intl.RelativeTimeFormat("en", { numeric: "auto" });
  const minutes = Math.floor((now - time) / 60_000);
  if (minutes < 1) return "just now";
  if (minutes < 60) return ago.format(-minutes, "minute");
  if (minutes < 24 * 60) return ago.format(-Math.floor(minutes / 60), "hour");
  const midnight = (moment: number) => new Date(moment).setHours(0, 0, 0, 0);
  return ago.format(Math.round((midnight(time) - midnight(now)) / DAY), "day");
}
