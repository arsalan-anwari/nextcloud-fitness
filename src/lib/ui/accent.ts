import { invoke, isTauri } from "@tauri-apps/api/core";

export type SystemPalette = Record<
  "accent1_0" | "accent1_200" | "accent1_600" | "accent1_800",
  string
>;

export function accentProperties(palette: SystemPalette) {
  return {
    "--accent": `light-dark(${palette.accent1_600}, ${palette.accent1_200})`,
    "--on-accent": `light-dark(${palette.accent1_0}, ${palette.accent1_800})`
  };
}

async function applySystemAccent() {
  const palette = await invoke<SystemPalette | null>("plugin:system-accent|palette");
  if (!palette) return;
  for (const [name, value] of Object.entries(accentProperties(palette))) {
    document.documentElement.style.setProperty(name, value);
  }
}

export function followSystemAccent() {
  if (!isTauri()) return;
  const update = () => {
    if (!document.hidden) applySystemAccent().catch(console.error);
  };
  update();
  document.addEventListener("visibilitychange", update);
}
