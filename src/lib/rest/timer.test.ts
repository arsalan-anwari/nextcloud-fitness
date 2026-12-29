import { invoke } from "@tauri-apps/api/core";
import { beforeEach, expect, test, vi } from "vitest";

const stored = vi.hoisted(() => {
  const items = new Map<string, string>();
  vi.stubGlobal("localStorage", {
    getItem: (key: string) => items.get(key) ?? null,
    setItem: (key: string, value: string) => items.set(key, value),
    removeItem: (key: string) => items.delete(key)
  });
  vi.stubGlobal("navigator", { userAgent: "Linux; Android 15" });
  return items;
});

vi.mock("@tauri-apps/api/core", () => ({
  isTauri: () => true,
  invoke: vi.fn(async () => {})
}));

import { formatRest, RestTimer } from "./timer.svelte";

const now = Date.UTC(2026, 11, 29);

beforeEach(() => {
  stored.clear();
  vi.mocked(invoke).mockClear();
  vi.useFakeTimers({ now });
});

test("formats minutes and seconds", () => {
  expect([5, 72, 900].map(formatRest)).toEqual(["0:05", "1:12", "15:00"]);
});

test("counts down to zero and stays there", () => {
  const timer = new RestTimer();
  expect(timer.secondsLeft).toBe(0);
  timer.start(90);
  expect(timer.secondsLeft).toBe(90);
  vi.setSystemTime(now + 89_001);
  expect(timer.secondsLeft).toBe(1);
  vi.setSystemTime(now + 90_000);
  expect(timer.secondsLeft).toBe(0);
  timer.addTime();
  expect(timer.secondsLeft).toBe(0);
});

test("adds time, replaces a running timer and skips", () => {
  const timer = new RestTimer();
  timer.start(90);
  timer.addTime();
  expect(timer.secondsLeft).toBe(105);
  timer.start(30);
  expect(timer.secondsLeft).toBe(30);
  timer.skip();
  expect(timer.secondsLeft).toBe(0);
  timer.start(0);
  expect(vi.mocked(invoke).mock.calls.map(([command]) => command)).toEqual([
    "plugin:rest-timer|start",
    "plugin:rest-timer|start",
    "plugin:rest-timer|start",
    "plugin:rest-timer|stop",
    "plugin:rest-timer|stop"
  ]);
});

test("keeps the remaining time and the settings after a restart", () => {
  const before = new RestTimer();
  expect([before.sound, before.vibration]).toEqual([true, true]);
  before.start(180);
  before.sound = false;
  vi.setSystemTime(now + 60_000);

  const after = new RestTimer();
  expect(after.secondsLeft).toBe(120);
  expect([after.sound, after.vibration]).toEqual([false, true]);
});

test("a changed setting reaches a timer that is already running", () => {
  const timer = new RestTimer();
  timer.vibration = false;
  expect(invoke).not.toHaveBeenCalled();
  timer.start(60);
  timer.sound = false;
  expect(invoke).toHaveBeenLastCalledWith("plugin:rest-timer|start", {
    endsAt: now + 60_000,
    sound: false,
    vibration: false
  });
});
