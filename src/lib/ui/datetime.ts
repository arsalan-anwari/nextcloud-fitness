import { DAY } from "../chart";

const localIso = (date: Date) =>
  new Date(date.getTime() - date.getTimezoneOffset() * 60_000).toISOString();

export function toDateTimeInput(date: Date) {
  return localIso(date).slice(0, 16);
}

/** Local time with the UTC offset, such as 2026-12-29T08:05:30+01:00 */
export function toRfc3339(date: Date) {
  const east = -date.getTimezoneOffset();
  const pad = (part: number) => String(Math.trunc(part)).padStart(2, "0");
  const offset = `${east < 0 ? "-" : "+"}${pad(Math.abs(east) / 60)}:${pad(Math.abs(east) % 60)}`;
  return localIso(date).slice(0, 19) + offset;
}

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
