import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

/** Matches Error in webdav.rs */
export type SyncError =
  /** No connection, or the server is down. Normal, the next sync tries again. */
  | "offline"
  | "certificate"
  | "redirected"
  /** No account on this phone, or the server does not accept the app password */
  | "signedOut"
  /** The server does not allow reading or writing the folder */
  | "forbidden"
  | "locked"
  | "storageFull"
  | "server"
  /** The database or the account on this phone */
  | "storage";

export interface SyncStatus {
  running: boolean;
  /** In UTC, null when this account never synced or there is no account */
  lastSuccess: string | null;
  /** Of the last sync, null when it succeeded */
  lastError: SyncError | null;
  /** Files on the server that this account's last sync could not read, or only in part */
  skipped: number;
}

/**
 * Resolves when the sync is done, also when it failed: see lastError. While one is running it
 * resolves at once, and the running one goes on until the latest changes are uploaded.
 */
export const syncNow = () => invoke<SyncStatus>("sync_now");

export const syncStatus = () => invoke<SyncStatus>("sync_status");

/**
 * The account this phone synced with before, null when it is the same one or there is no data on
 * this phone. Ask the user before the first sync after signing in: it uploads everything on this
 * phone to the new account. Rejects with a SyncError.
 */
export const otherAccount = () => invoke<{ server: string; userId: string } | null>("other_account");

/** Load the history again when this is called. Resolves to a function that stops listening. */
export const onMeasurementsChanged = (callback: () => void) =>
  listen("measurements-changed", callback);

/** Plans, the active workout with its sets, or exercise settings */
export const onWorkoutsChanged = (callback: () => void) => listen("workouts-changed", callback);

export const onGoalChanged = (callback: () => void) => listen("goal-changed", callback);

export const SYNC_ERRORS: Record<SyncError, string> = {
  offline: "Offline",
  certificate: "The server's certificate is not valid. Ask its administrator",
  redirected: "This server has a new address. Sign out and connect to that one",
  signedOut: "Nextcloud signed this phone out. Connect again",
  forbidden: "The app may not use the Fitness folder. Check its permissions in Nextcloud",
  locked: "The Fitness folder is in use. Try again later",
  storageFull: "Your Nextcloud is full. Free up some space",
  server: "The server has a problem. Try again later",
  storage: "Something went wrong on this phone. Restart the app"
};

/** These stay until the user does something */
export const NEEDS_USER: SyncError[] = ["certificate", "redirected", "signedOut", "forbidden", "storageFull"];
