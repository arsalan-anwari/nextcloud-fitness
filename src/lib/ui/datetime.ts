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
