import type { Area } from "./artwork";

export const MUSCLE_AREAS = new Map<string, readonly Area[]>([
  ["Adductors", ["Adductors"]],
  ["Back", ["Upper Back", "Lats", "Lower Back"]],
  ["Biceps", ["Biceps"]],
  ["Calves", ["Calves"]],
  ["Cardio", []],
  ["Chest", ["Chest"]],
  ["Core", ["Core"]],
  ["Forearms", ["Forearms"]],
  ["Glutes", ["Glutes"]],
  ["Grip", ["Forearms"]],
  ["Hamstrings", ["Hamstrings"]],
  ["Hips", ["Glutes", "Adductors"]],
  ["Lats", ["Lats"]],
  ["Legs", ["Quads", "Hamstrings", "Adductors", "Calves"]],
  ["Lower Back", ["Lower Back"]],
  ["Mobility", []],
  ["Posterior Chain", ["Lower Back", "Glutes", "Hamstrings"]],
  ["Quads", ["Quads"]],
  ["Rear Delts", ["Rear Delts"]],
  ["Shoulders", ["Shoulders"]],
  ["Triceps", ["Triceps"]],
  ["Upper Back", ["Upper Back"]]
]);
