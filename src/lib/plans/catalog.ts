import { invoke } from "@tauri-apps/api/core";
import { change } from "../change";
import type { Plan } from "../workouts";

export interface PlanSummary {
  id: string;
  version: number;
  title: string;
  summary: string;
  level: "beginner" | "intermediate" | "advanced";
  weeks: number;
  days_per_week: number;
}

export interface LibraryPlan extends PlanSummary {
  /** null when it is not on this phone. There is an update when its version is lower. */
  installed: {
    version: number;
    /** Changed by the user. An update keeps that version as a separate plan. */
    edited: boolean;
    /** It has workouts left in the active round, so it can't be updated now */
    following: boolean;
  } | null;
}

/** Matches Error in library.rs. Every command below rejects with one of these. */
export type LibraryError =
  /** No connection, or it broke */
  | "offline"
  /** The file is not there, or the server has a problem */
  | "server"
  /** Not a valid plan, or the library changed. Refresh the library and try again. */
  | "invalid"
  /** The plan is being followed. Finish it or start another plan before updating. */
  | "following"
  /** Something went wrong on this phone */
  | "storage";

export interface Library {
  plans: LibraryPlan[];
  /** Why it could not be refreshed. The plans are then from the last time it worked. */
  error: LibraryError | null;
}

/** Only makes a request with refresh, so use that when the user opens the library. */
export const getLibrary = (refresh: boolean) => invoke<Library>("get_library", { refresh });

/** Downloads a plan without installing it. It has no drawings yet. */
export const previewPlan = (id: string) => invoke<Plan>("preview_plan", { id });

/** Installs a plan or updates it, with its drawings. When it fails nothing has changed. */
export const installPlan = (id: string) => change<void>("install_plan", { id });

/**
 * The drawing of a plan's own exercise, one data URL per pose. Empty when there is none yet.
 * Use these only in an img tag or a CSS mask, never as markup, because the files are untrusted.
 */
export const getDrawing = (plan: string, exercise: string) =>
  invoke<string[]>("get_drawing", { plan, exercise });

/**
 * Downloads the drawings that are missing, for plans that came from another phone. Makes no
 * request when there are none. Resolves to true when there are new ones, so load them again.
 */
export const fetchDrawings = () => invoke<boolean>("fetch_drawings");
