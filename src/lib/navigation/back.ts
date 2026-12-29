import { exit, onBackButtonPress } from "@tauri-apps/api/app";
import { isTauri } from "@tauri-apps/api/core";
import { nav, type Navigation } from "./nav.svelte";

export function handleBack(navigation: Navigation, closeOverlay: () => boolean, leave: () => void) {
  if (!closeOverlay() && !navigation.back()) leave();
}

// An open Bits UI layer closes on Escape and cancels the event, so this needs no list of open dialogs.
function closeOverlay() {
  return !document.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", cancelable: true }));
}

export function listenForBackButton() {
  if (!isTauri()) return;
  onBackButtonPress(() => handleBack(nav, closeOverlay, () => void exit())).catch(console.error);
}
