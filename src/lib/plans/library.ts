import { currentSync } from "../currentSync.svelte";
import {
  fetchDrawings,
  getDrawing,
  getLibrary,
  installPlan,
  previewPlan,
  type LibraryError,
  type LibraryPlan,
  type PlanSummary
} from "./catalog";
import { planLength } from "./draft";

export const LEVELS: Record<PlanSummary["level"], string> = {
  beginner: "Beginner",
  intermediate: "Medium",
  advanced: "Advanced"
};

export const planFacts = ({ level, weeks, days_per_week }: PlanSummary) =>
  `${LEVELS[level]}, ${planLength(weeks, days_per_week)}`;

const LIBRARY_ERRORS: Record<LibraryError, string> = {
  offline: "Offline",
  server: "The plan library has a problem. Try again later",
  invalid: "The download is not valid. Try again later",
  following: "Finish this plan first, then update it",
  storage: "Something went wrong on this phone. Restart the app"
};

export const libraryProblem = (error: unknown) =>
  LIBRARY_ERRORS[error as LibraryError] ?? "Something went wrong. Try again";

export const hasUpdate = ({ version, installed }: LibraryPlan) => installed !== null && installed.version < version;

/** A plan that is newer than the saved list is invalid until the list is refreshed */
async function withFreshList<T>(ask: () => Promise<T>) {
  try {
    return await ask();
  } catch (error) {
    if (error !== "invalid") throw error;
    await getLibrary(true);
    return ask();
  }
}

export const openPreview = (id: string) => withFreshList(() => previewPlan(id));

/** Adds or updates. The user can be on any screen when it is done, so all of them load again. */
export async function addPlan(id: string) {
  await withFreshList(() => installPlan(id));
  currentSync.workoutsVersion++;
}

let fetching: Promise<unknown> | null = null;

/** Downloads the drawings first when they are missing. Empty when that did not work. */
export async function loadDrawing(plan: string, exercise: string) {
  const frames = await getDrawing(plan, exercise);
  if (frames.length) return frames;
  fetching ??= fetchDrawings()
    .catch(() => false)
    .finally(() => (fetching = null));
  await fetching;
  return getDrawing(plan, exercise);
}
