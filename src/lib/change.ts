import { invoke } from "@tauri-apps/api/core";
import { currentSync } from "./currentSync.svelte";

/** Runs a command that changes synced data. Set later when more changes are likely to follow. */
export async function change<T>(command: string, args?: Record<string, unknown>, later = false) {
  const result = await invoke<T>(command, args);
  currentSync.soon(later);
  return result;
}
