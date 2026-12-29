import { invoke } from "@tauri-apps/api/core";
import data from "./exercises.json";

export interface Exercise {
  id: string;
  name: string;
  primary_muscle: string;
  secondary_muscles: string[];
  equipment: string;
  difficulty: string;
  type: string;
  description?: string;
  steps?: string[];
  mistakes?: string[];
  youtube_id?: string;
  youtube_channel?: string;
}

export const exercises: Exercise[] = data.exercises;

type Update = Pick<Exercise, "id"> &
  Record<"youtube_id" | "youtube_channel" | "description", string | null> &
  Record<"steps" | "mistakes", string[] | null>;

/** First what was downloaded before, then what is new. Rejects with a LibraryError. */
export async function updateExercises() {
  for (const refresh of [false, true]) {
    for (const update of await invoke<Update[]>("get_exercises", { refresh })) {
      const exercise = exercises.find(({ id }) => id === update.id);
      if (!exercise) continue;
      exercise.youtube_id = update.youtube_id ?? undefined;
      exercise.youtube_channel = update.youtube_channel ?? undefined;
      exercise.description = update.description ?? exercise.description;
      exercise.steps = update.steps ?? exercise.steps;
      exercise.mistakes = update.mistakes ?? exercise.mistakes;
    }
  }
}

export const DIFFICULTIES = ["beginner", "intermediate", "advanced"];
export const TYPES = ["strength", "cardio", "stretching"];
export const EQUIPMENT = [...new Set(exercises.map(({ equipment }) => equipment))].sort();

export const capitalize = (text: string) => text.charAt(0).toUpperCase() + text.slice(1);
