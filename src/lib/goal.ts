import { invoke } from "@tauri-apps/api/core";
import { DAY, trend, type Point } from "./chart";
import { formatDate, formatValue } from "./format";
import { METRICS } from "./measurements";

export type GoalKind = "cut" | "gain" | "maintain";

export interface Goal {
  kind: GoalKind;
  targetKg: number;
  /** Always positive, null for maintain */
  weeklyRateKg: number | null;
  /** RFC 3339 with the UTC offset, weights from this day on count for the check */
  startedAt: string;
}

export type Verdict =
  | "on-track"
  | "too-fast"
  | "too-slow"
  | "wrong-way"
  | "above"
  | "below"
  | "reached"
  | "not-enough";

/** Matches check in goal.rs */
export const RATE_LIMITS = { min: 0.1, max: 2 };
export const START_RATE = { cut: 0.5, gain: 0.2, maintain: null };

const PERIOD_DAYS = 28;
const MIN_WEIGH_DAYS = 4;
const MIN_SPREAD_DAYS = 20;
const MAX_AGE_DAYS = 10;
const MAX_TOLERANCE = 0.25;
const WRONG_WAY = 0.1;
const BAND = 0.02;

const direction = (kind: GoalKind) => ({ cut: -1, gain: 1, maintain: 0 })[kind];
const startOfDay = (time: number) => new Date(time).setHours(0, 0, 0, 0);
const daysBetween = (from: number, to: number) => Math.round((to - from) / DAY);

function dailyAverages(points: Point[]) {
  const days = new Map<number, number[]>();
  for (const { time, value } of points) {
    const day = startOfDay(time);
    days.set(day, [...(days.get(day) ?? []), value]);
  }
  return [...days].map(([time, values]) => ({
    time,
    value: values.reduce((sum, value) => sum + value) / values.length
  }));
}

/** Slope of the straight line that fits the points best, in kg a week */
function weeklyChange(points: Point[]) {
  const mean = (values: number[]) => values.reduce((sum, value) => sum + value) / values.length;
  const time = mean(points.map((point) => point.time));
  const value = mean(points.map((point) => point.value));
  let shared = 0;
  let spread = 0;
  for (const point of points) {
    shared += (point.time - time) * (point.value - value);
    spread += (point.time - time) ** 2;
  }
  return (shared / spread) * 7 * DAY;
}

/** The trend as it was on that day: later weights would change it, and a reached target could be lost again */
const levelAt = (weights: Point[], time: number) =>
  trend(weights.filter((point) => point.time <= time && point.time > time - 15 * DAY)).at(-1)!.value;

/** Weights oldest first. The change is in kg a week, null when the verdict does not rest on it. */
export function judge(
  { kind, targetKg, weeklyRateKg, startedAt }: Goal,
  weights: Point[],
  now: number
): { verdict: Verdict; change: number | null } {
  const notEnough = { verdict: "not-enough" as const, change: null };
  const start = startOfDay(Date.parse(startedAt));
  const all = dailyAverages(weights.filter(({ time }) => time >= start));
  const last = all.at(-1)?.time ?? 0;
  const days = all.filter(({ time }) => daysBetween(time, last) <= PERIOD_DAYS);
  if (days.length < MIN_WEIGH_DAYS || daysBetween(last, startOfDay(now)) > MAX_AGE_DAYS) return notEnough;

  const level = levelAt(weights, weights.at(-1)!.time);
  const band = targetKg * BAND;
  const sign = direction(kind);
  if (sign !== 0) {
    const past = (value: number) => sign * (value - targetKg) >= 0;
    const levels = weights.filter(({ time }) => time >= start).map(({ time }) => levelAt(weights, time));
    const crossed = !past(levels[0]) && levels.some(past);
    if (past(level) || (crossed && Math.abs(level - targetKg) <= band)) {
      return { verdict: "reached", change: null };
    }
  }
  if (daysBetween(days[0].time, last) < MIN_SPREAD_DAYS) return notEnough;

  const change = weeklyChange(days);
  if (weeklyRateKg === null) {
    const verdict = level > targetKg + band ? "above" : level < targetKg - band ? "below" : "on-track";
    return { verdict, change };
  }
  const progress = sign * change;
  const tolerance = Math.min(MAX_TOLERANCE, weeklyRateKg / 2);
  if (progress < -WRONG_WAY) return { verdict: "wrong-way", change };
  if (progress < weeklyRateKg - tolerance) return { verdict: "too-slow", change };
  if (progress > weeklyRateKg + tolerance) return { verdict: "too-fast", change };
  return { verdict: "on-track", change };
}

/** Matches check in goal.rs */
export function targetLimits(kind: GoalKind, weight: number) {
  const step = (change: number) => Math.round((weight + change) * 10) / 10;
  const { min, max } = METRICS.weight;
  return {
    cut: { min, max: step(-0.1) },
    gain: { min: step(0.1), max },
    maintain: {
      min: Math.ceil(weight * (1 - BAND) * 10) / 10,
      max: Math.floor(weight * (1 + BAND) * 10) / 10
    }
  }[kind];
}

export const startTarget = (kind: GoalKind, weight: number) =>
  ({ cut: Math.floor(weight * 0.95), gain: Math.ceil(weight * 1.03), maintain: weight })[kind];

/** NHS: lose 0.5 to 1 kg a week. Iraki et al. 2019: gain at most 0.5% of body weight a week. */
export const fastRate = (kind: GoalKind, weight: number) => (kind === "cut" ? 1 : weight * 0.005);

/** When the target is reached at the weekly rate, or null when there is nothing left to go */
export function reachTime({ kind, targetKg, weeklyRateKg }: Omit<Goal, "startedAt">, weights: Point[], now: number) {
  const level = trend(weights).at(-1)?.value;
  if (level === undefined || weeklyRateKg === null) return null;
  const left = direction(kind) * (targetKg - level);
  return left > 0 ? now + (left / weeklyRateKg) * 7 * DAY : null;
}

export const formatRate = (kg: number) =>
  formatValue("weight", kg, { maximumFractionDigits: 2, signDisplay: "exceptZero" });

/** A short text for a row that opens the goal screen, such as "Goal: cut to 78 kg" */
export function goalText(goal: Goal | null) {
  if (!goal) return "Set a goal";
  return `Goal: ${goal.kind}${goal.kind === "maintain" ? "" : " to"} ${formatValue("weight", goal.targetKg)}`;
}

export function verdictText(goal: Goal, verdict: Verdict, weights: Point[], now: number) {
  const doing = goal.kind === "cut" ? "Losing" : "Gaining";
  const [up, down] = goal.kind === "cut" ? ["up", "down"] : ["down", "up"];
  const band = goal.targetKg * BAND;
  const range = `Your range is ${formatValue("weight", goal.targetKg - band)} to ${formatValue("weight", goal.targetKg + band)}.`;
  const reach = reachTime(goal, weights, now);
  const texts: Record<Verdict, { title: string; detail?: string }> = {
    "on-track": {
      title: "On track",
      detail: reach ? `Around ${formatDate(reach)} at your target rate.` : range
    },
    "too-fast": { title: `${doing} faster than your target rate` },
    "too-slow": { title: `${doing} slower than your target rate` },
    "wrong-way": { title: `Your weight is going ${up}, not ${down}` },
    above: { title: "Above your range", detail: range },
    below: { title: "Below your range", detail: range },
    reached: { title: "Target reached", detail: "You can set a new goal, for example to maintain this weight." },
    "not-enough": {
      title: "Not enough data yet",
      detail: `This needs your weight on ${MIN_WEIGH_DAYS} or more days, spread over 3 weeks, and one from the last ${MAX_AGE_DAYS} days.`
    }
  };
  return texts[verdict];
}

export const getGoal = () => invoke<Goal | null>("get_goal");

/** Replaces the current goal */
export const saveGoal = (goal: Goal) => invoke<void>("save_goal", { goal });

export const deleteGoal = () => invoke<void>("delete_goal");
