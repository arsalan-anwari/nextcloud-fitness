import type { Component } from "svelte";

export type Tab = "explore" | "home" | "plan";

type Props = Record<string, any>;

interface SubScreen {
  component: Component<any, any, any>;
  props: Props;
  fullScreen: boolean;
}

export class Navigation {
  tab = $state<Tab>("home");
  #stacks = $state.raw<Record<Tab, SubScreen[]>>({ explore: [], home: [], plan: [] });

  get stack() {
    return this.#stacks[this.tab];
  }

  get tabBarVisible() {
    return !this.stack.some((screen) => screen.fullScreen);
  }

  select(tab: Tab) {
    if (tab === this.tab) this.#setStack([]);
    this.tab = tab;
  }

  open<P extends Props>(component: Component<P, any, any>, props: P) {
    this.#setStack([...this.stack, { component, props, fullScreen: false }]);
  }

  openFullScreen<P extends Props>(component: Component<P, any, any>, props: P) {
    this.#setStack([...this.stack, { component, props, fullScreen: true }]);
  }

  back() {
    if (this.stack.length > 0) {
      this.#setStack(this.stack.slice(0, -1));
      return true;
    }
    if (this.tab !== "home") {
      this.tab = "home";
      return true;
    }
    return false;
  }

  #setStack(stack: SubScreen[]) {
    this.#stacks = { ...this.#stacks, [this.tab]: stack };
  }
}

export const nav = new Navigation();
