import { getGoal } from "./goal";
import { Loaded } from "./loaded.svelte";

/** One copy for all screens, because a screen below another one stays mounted. null without a goal. */
export const currentGoal = new Loaded(getGoal);
