export interface Point {
  time: number;
  value: number;
}

export const DAY = 86_400_000;
const LONGEST_GAP = 45 * DAY;
const SPREAD = 5 * DAY;

/** Average of the days around each point, where a nearby day counts more than a far one */
export function trend(points: Point[]): Point[] {
  let start = 0;
  return points.map(({ time }) => {
    while (points[start].time < time - 3 * SPREAD) start++;
    let sum = 0;
    let total = 0;
    for (let i = start; i < points.length && points[i].time <= time + 3 * SPREAD; i++) {
      const share = Math.exp(-(((points[i].time - time) / SPREAD) ** 2) / 2);
      sum += share * points[i].value;
      total += share;
    }
    return { time, value: sum / total };
  });
}

/** Splits the points where nothing was measured for a long time, so no line is drawn there */
export function splitAtGaps(points: Point[]) {
  const parts: Point[][] = [];
  points.forEach((point, i) => {
    if (i === 0 || point.time - points[i - 1].time > LONGEST_GAP) parts.push([]);
    parts.at(-1)!.push(point);
  });
  return parts;
}

export function nearest<P extends Point>(points: P[], time: number) {
  return points.reduce((best, point) =>
    Math.abs(point.time - time) < Math.abs(best.time - time) ? point : best
  );
}

const PERIODS = [
  { days: 7, slack: 2, period: "week" },
  { days: 30, slack: 9, period: "month" }
];

/** The change up to the last point, or null without a point about a week or month before it */
export function recentChange(points: Point[], now: number) {
  const last = points.at(-1);
  if (!last) return null;
  for (const { days, slack, period } of PERIODS) {
    if (now - last.time > days * DAY) continue;
    const target = last.time - days * DAY;
    const before = nearest(points, target);
    if (Math.abs(before.time - target) <= slack * DAY) {
      return { change: Math.round((last.value - before.value) * 10) / 10, period };
    }
  }
  return null;
}

/** Round numbers that enclose all values, lowest first */
export function ticks(values: number[]) {
  const low = Math.min(...values);
  const high = Math.max(...values);
  const rough = Math.max(high - low, 1) / 3;
  const power = 10 ** Math.floor(Math.log10(rough));
  const step = [1, 2, 5, 10].map((n) => n * power).find((n) => n >= rough)!;
  const first = Math.floor(low / step);
  const count = Math.max(Math.ceil(high / step), first + 1) - first;
  return Array.from({ length: count + 1 }, (_, i) => Number(((first + i) * step).toFixed(1)));
}
