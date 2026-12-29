import { getGoal, type Goal } from "./goal";

/** One copy for all screens, because a screen below another one stays mounted */
class CurrentGoal {
  /** null without a goal, undefined until the first load */
  value = $state.raw<Goal | null>();
  failed = $state(false);

  load = async () => {
    try {
      this.value = await getGoal();
      this.failed = false;
    } catch (error) {
      console.error(error);
      this.failed = true;
    }
  };
}

export const currentGoal = new CurrentGoal();
