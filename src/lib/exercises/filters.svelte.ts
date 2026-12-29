import type { Area } from "../body/artwork";
import { MUSCLE_AREAS } from "../body/muscles";
import type { Exercise } from "./exercises";

export class Filters {
  search = $state("");
  area = $state<Area | "">("");
  equipment = $state("");
  difficulty = $state("");
  type = $state("");

  /** Without the muscle, which shows on the body */
  get count() {
    return [this.search.trim(), this.equipment, this.difficulty, this.type].filter(Boolean).length;
  }

  clear() {
    this.search = this.area = this.equipment = this.difficulty = this.type = "";
  }
}

export const exploreFilters = new Filters();

const lettersAndDigits = (text: string) => text.toLowerCase().replace(/[^\p{L}\p{N}\s]/gu, "");

export function findExercises(exercises: readonly Exercise[], filters: Filters) {
  const { area, equipment, difficulty, type } = filters;
  const words = lettersAndDigits(filters.search.replaceAll("-", " ")).split(/\s+/);
  const works = (muscle: string) => !area || !!MUSCLE_AREAS.get(muscle)?.includes(area);

  const found = exercises.filter((exercise) => {
    const name = lettersAndDigits(exercise.name).replace(/\s/g, "");
    return (
      words.every((word) => name.includes(word)) &&
      (!equipment || exercise.equipment === equipment) &&
      (!difficulty || exercise.difficulty === difficulty) &&
      (!type || exercise.type === type)
    );
  });
  return {
    primary: found.filter((exercise) => works(exercise.primary_muscle)),
    secondary: found.filter(
      (exercise) => !works(exercise.primary_muscle) && exercise.secondary_muscles.some(works)
    )
  };
}
