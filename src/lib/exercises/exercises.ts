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

export const DIFFICULTIES = ["beginner", "intermediate", "advanced"];
export const TYPES = ["strength", "cardio", "stretching"];
export const EQUIPMENT = [...new Set(exercises.map(({ equipment }) => equipment))].sort();

export const capitalize = (text: string) => text.charAt(0).toUpperCase() + text.slice(1);
