import { invoke } from "@tauri-apps/api/core";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import rust from "../../src-tauri/src/webdav.rs?raw";
import { CurrentSync, currentSync } from "./currentSync.svelte";
import { deleteGoal, saveGoal } from "./goal";
import { addMeasurement, deleteMeasurement, editMeasurement } from "./measurements";
import { NEEDS_USER, SYNC_ERRORS, type SyncError, type SyncStatus } from "./sync";
import {
  changeItem,
  deletePlan,
  finishWorkout,
  logSet,
  saveExerciseSettings,
  savePlan,
  startPlan,
  undoSet,
  type Plan
} from "./workouts";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));

const now = Date.UTC(2026, 11, 29, 9);
const done = (status: Partial<SyncStatus> = {}): SyncStatus => ({
  running: false,
  lastSuccess: new Date(now - 5 * 60_000).toISOString(),
  lastError: null,
  skipped: 0,
  ...status
});

let status: SyncStatus;
let answer: () => Promise<SyncStatus>;

const syncs = () => vi.mocked(invoke).mock.calls.filter(([command]) => command === "sync_now").length;
const settle = () => vi.advanceTimersByTimeAsync(0);

async function finished(result: Partial<SyncStatus>) {
  status = done(result);
  const sync = new CurrentSync();
  sync.follow("a");
  await settle();
  return sync;
}

beforeEach(() => {
  vi.useFakeTimers({ now });
  vi.spyOn(console, "error").mockImplementation(() => {});
  status = done();
  answer = async () => status;
  vi.mocked(invoke).mockReset();
  vi.mocked(invoke).mockImplementation(async (command) => {
    if (command === "sync_now") return answer();
    if (command === "sync_status") return status;
  });
});

afterEach(() => {
  currentSync.follow(null);
  vi.useRealTimers();
});

test("every error kind in Rust has a sentence", () => {
  const kinds = rust.match(/pub enum Error \{(.*?)\n\}/s)![1].match(/^ {4}\w+(?=,)/gm)!;
  expect(kinds.map((kind) => kind.trim().replace(/^./, (first) => first.toLowerCase())).sort()).toEqual(
    Object.keys(SYNC_ERRORS).sort()
  );
  for (const text of Object.values(SYNC_ERRORS)) expect(text).toMatch(/^[A-Z].{5,85}$/);
});

test("syncs when an account appears and never without one", async () => {
  const sync = new CurrentSync();
  sync.follow(null);
  sync.sync();
  sync.soon();
  await vi.advanceTimersByTimeAsync(5000);
  expect([syncs(), sync.running]).toEqual([0, false]);
  sync.follow("a");
  expect([sync.running, sync.text]).toEqual([true, "Syncing..."]);
  await settle();
  expect([syncs(), sync.running, sync.text]).toEqual([1, false, "Synced 5 minutes ago"]);
});

const measuredAt = "2026-12-29T08:00:00Z";
const workout = { roundId: "r", week: 1, day: 1 };
const set = { ...workout, item: 0, exercise: "squat", reps: 8, seconds: null, weightKg: 40, doneAt: measuredAt };

test.each<[string, number, () => Promise<unknown>]>([
  ["add_measurement", 1000, () => addMeasurement({ metric: "weight", value: 82, measuredAt })],
  ["edit_measurement", 1000, () => editMeasurement({ id: "1", value: 82, measuredAt })],
  ["delete_measurement", 1000, () => deleteMeasurement("1")],
  ["save_goal", 1000, () => saveGoal({ kind: "cut", targetKg: 78, weeklyRateKg: 0.5, startedAt: measuredAt })],
  ["delete_goal", 1000, () => deleteGoal()],
  ["save_plan", 1000, () => savePlan({} as Plan)],
  ["delete_plan", 1000, () => deletePlan("1")],
  ["start_plan", 1000, () => startPlan("1", null, false)],
  ["finish_workout", 1000, () => finishWorkout(workout)],
  ["log_set", 10_000, () => logSet(set)],
  ["undo_set", 10_000, () => undoSet("1")],
  ["change_item", 10_000, () => changeItem({ ...workout, item: 0, exercise: "squat", skipped: true })],
  ["save_exercise_settings", 10_000, () => saveExerciseSettings("squat", { reps: 8, weightKg: null, restSeconds: null })]
])("%s syncs after %i ms, and quick ones together", async (command, wait, change) => {
  currentSync.follow("a");
  await settle();
  await change();
  await vi.advanceTimersByTimeAsync(wait - 1);
  await change();
  expect(vi.mocked(invoke).mock.lastCall![0]).toBe(command);
  await vi.advanceTimersByTimeAsync(wait - 1);
  expect(syncs()).toBe(1);
  await vi.advanceTimersByTimeAsync(1);
  expect(syncs()).toBe(2);
});

test("a set never delays a change that syncs soon, and is in the same sync", async () => {
  const sync = await finished({});
  sync.soon();
  sync.soon(true);
  await vi.advanceTimersByTimeAsync(1000);
  expect(syncs()).toBe(2);
  sync.soon(true);
  sync.soon();
  await vi.advanceTimersByTimeAsync(1000);
  expect(syncs()).toBe(3);
  await vi.advanceTimersByTimeAsync(20_000);
  expect(syncs()).toBe(3);
});

test("leaving the app syncs a waiting change at once, and only then", async () => {
  const sync = await finished({});
  sync.hurry();
  expect(syncs()).toBe(1);
  sync.soon(true);
  sync.hurry();
  await vi.advanceTimersByTimeAsync(20_000);
  expect(syncs()).toBe(2);
});

test("a change that failed does not sync", async () => {
  currentSync.follow("a");
  await settle();
  vi.mocked(invoke).mockRejectedValueOnce("storage");
  await expect(deleteMeasurement("1")).rejects.toBe("storage");
  await vi.advanceTimersByTimeAsync(5000);
  expect(syncs()).toBe(1);
});

test("a lost answer does not keep it syncing", async () => {
  answer = () => new Promise(() => {});
  status = done({ running: true });
  const sync = new CurrentSync();
  sync.follow("a");
  await vi.advanceTimersByTimeAsync(6000);
  expect(sync.text).toBe("Syncing...");
  status = done();
  await vi.advanceTimersByTimeAsync(2000);
  expect([sync.running, sync.text]).toEqual([false, "Synced 5 minutes ago"]);
  expect(vi.getTimerCount()).toBe(0);
});

test("never shows the time or skipped files of the account before it", async () => {
  const sync = await finished({ skipped: 2 });
  const old = Promise.withResolvers<SyncStatus>();
  answer = () => old.promise;
  sync.sync();
  sync.follow(null);
  expect([sync.running, sync.skipped]).toEqual([false, ""]);

  answer = async () => done({ running: true, skipped: 2 });
  sync.follow("b");
  old.resolve(done({ skipped: 2 }));
  await settle();
  expect([sync.text, sync.skipped]).toEqual(["Syncing...", ""]);
  status = done({ lastSuccess: null, lastError: "offline", skipped: 2 });
  await vi.advanceTimersByTimeAsync(2000);
  expect([sync.text, sync.skipped]).toEqual(["Offline. Not synced yet", ""]);
});

test("asks before data of another account is uploaded", async () => {
  let other: unknown = { server: "https://old/", userId: "me" };
  vi.mocked(invoke).mockImplementation(async (command) => {
    if (command === "other_account") return other;
    return command === "sync_now" ? answer() : status;
  });
  const sync = new CurrentSync();
  sync.follow("b");
  sync.soon();
  await vi.advanceTimersByTimeAsync(5000);
  sync.sync();
  await settle();
  expect([syncs(), sync.other, sync.running]).toEqual([0, other, false]);
  sync.accept();
  await settle();
  expect([syncs(), sync.other]).toEqual([1, null]);

  sync.follow("c");
  await settle();
  sync.follow(null);
  expect([syncs(), sync.other]).toEqual([1, null]);
  other = null;
  sync.follow("a");
  await settle();
  expect(syncs()).toBe(2);
});

test("an account that is gone during the question is never synced", async () => {
  const slow = Promise.withResolvers<null>();
  vi.mocked(invoke).mockImplementation((command) =>
    command === "other_account" ? slow.promise : Promise.resolve(status)
  );
  const sync = new CurrentSync();
  sync.follow("a");
  sync.follow(null);
  slow.resolve(null);
  await settle();
  expect([syncs(), sync.running]).toEqual([0, false]);
});

test("nothing is uploaded when the question itself fails", async () => {
  vi.mocked(invoke).mockImplementation(async (command) => {
    if (command === "other_account") throw "signedOut";
    return status;
  });
  const sync = new CurrentSync();
  sync.follow("a");
  await settle();
  expect([syncs(), sync.error]).toEqual([0, "signedOut"]);
});

test("a change just before signing out does not sync the next account twice", async () => {
  const sync = await finished({});
  sync.soon();
  sync.follow(null);
  sync.follow("b");
  await vi.advanceTimersByTimeAsync(5000);
  expect(syncs()).toBe(2);
});

test("offline is quiet, other errors are not", async () => {
  const offline = await finished({ lastError: "offline" });
  expect([offline.text, offline.problem, offline.needsUser]).toEqual(["Offline. Synced 5 minutes ago", "", false]);
  for (const kind of Object.keys(SYNC_ERRORS).filter((kind) => kind !== "offline") as SyncError[]) {
    const sync = await finished({ lastError: kind });
    expect([sync.problem, sync.needsUser]).toEqual([SYNC_ERRORS[kind], NEEDS_USER.includes(kind)]);
  }
});

test("a refused password is not tried again until the user connects again", async () => {
  const sync = await finished({ lastError: "signedOut" });
  sync.sync();
  expect(syncs()).toBe(1);
  sync.follow(null);
  sync.follow("a");
  await settle();
  expect(syncs()).toBe(2);
});

test("a sync that rejects is a problem on this phone", async () => {
  answer = () => Promise.reject("storage");
  const sync = new CurrentSync();
  sync.follow("a");
  await settle();
  expect([sync.running, sync.problem]).toEqual([false, SYNC_ERRORS.storage]);
  expect((await finished({ lastError: "storage" })).text).toBe("");
});

test("counts the files that could not be read", async () => {
  expect((await finished({ skipped: 1 })).skipped).toBe("1 file could not be read");
  expect((await finished({ skipped: 2 })).skipped).toBe("2 files could not be read");
  expect((await finished({})).skipped).toBe("");
});
