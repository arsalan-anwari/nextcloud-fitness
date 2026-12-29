import type { Component } from "svelte";
import { expect, test, vi } from "vitest";
import { handleBack } from "./back";
import { Navigation } from "./nav.svelte";

const screen = (() => {}) as unknown as Component<{ id?: string }>;

test("starts on Home and keeps a stack per tab", () => {
  const nav = new Navigation();
  expect(nav.tab).toBe("home");
  nav.select("explore");
  nav.open(screen, { id: "chest" });
  nav.select("plan");
  expect(nav.stack).toEqual([]);
  nav.select("explore");
  expect(nav.stack.map((entry) => entry.props)).toEqual([{ id: "chest" }]);
  nav.select("explore");
  expect(nav.stack).toEqual([]);
});

test("hides the tab bar for as long as a full screen is open", () => {
  const nav = new Navigation();
  nav.open(screen, {});
  expect(nav.tabBarVisible).toBe(true);
  nav.openFullScreen(screen, {});
  nav.open(screen, {});
  expect(nav.tabBarVisible).toBe(false);
  nav.back();
  nav.back();
  expect(nav.tabBarVisible).toBe(true);
});

test("back closes an overlay, then sub screens, then the tab, then leaves", () => {
  const nav = new Navigation();
  const leave = vi.fn();
  let overlay = true;
  const press = () =>
    handleBack(
      nav,
      () => {
        const wasOpen = overlay;
        overlay = false;
        return wasOpen;
      },
      leave
    );
  nav.select("explore");
  nav.open(screen, {});

  press();
  expect(nav.stack).toHaveLength(1);
  press();
  expect([nav.tab, nav.stack.length]).toEqual(["explore", 0]);
  press();
  expect(nav.tab).toBe("home");
  expect(leave).not.toHaveBeenCalled();
  press();
  expect(leave).toHaveBeenCalledOnce();
});
