import { createSubscriber } from "svelte/reactivity";
import { NEEDS_USER, otherAccount, SYNC_ERRORS, syncNow, syncStatus, type SyncError, type SyncStatus } from "./sync";
import { formatAgo } from "./ui/datetime";

const SOON = 1000;
/** Every sync uploads the whole month of workouts again, so the sets of an exercise go together */
const LATER = 10_000;
const CHECK = 2000;

/** One copy for all screens, because a sync belongs to the account and not to a screen */
export class CurrentSync {
  running = $state(false);
  /** Goes up when plans, workouts or exercise settings may have changed on another phone */
  workoutsVersion = $state(0);
  /** Of the last sync that finished with this account. Before that, Rust can still give the old one. */
  last = $state.raw<SyncStatus | null>(null);
  /** The account this phone synced with before. Nothing syncs until the user has answered for this one. */
  other = $state.raw<Awaited<ReturnType<typeof otherAccount>>>(null);
  #allowed = false;
  #account: string | null = null;
  #session = 0;
  /** The sync that a change is waiting for */
  #waiting: { timer: ReturnType<typeof setTimeout>; later: boolean } | null = null;
  #check?: ReturnType<typeof setInterval>;
  #clock = createSubscriber((update) => {
    const interval = setInterval(update, 30_000);
    return () => clearInterval(interval);
  });

  get error() {
    return this.last?.lastError ?? null;
  }

  get needsUser() {
    return this.error !== null && NEEDS_USER.includes(this.error);
  }

  /** What went wrong, empty when offline because that is normal */
  get problem() {
    return this.error && this.error !== "offline" ? SYNC_ERRORS[this.error] : "";
  }

  get text() {
    if (this.running || !this.last) return "Syncing...";
    this.#clock();
    const { lastSuccess, lastError } = this.last;
    // This can fail before Rust forgets the time of the account before it.
    if (lastError === "storage") return "";
    const synced = lastSuccess ? `Synced ${formatAgo(Date.parse(lastSuccess))}` : "Not synced yet";
    return lastError === "offline" ? `${SYNC_ERRORS.offline}. ${synced}` : synced;
  }

  get skipped() {
    const count = this.last?.lastError === null ? this.last.skipped : 0;
    if (count === 0) return "";
    return `${count} ${count === 1 ? "file" : "files"} could not be read`;
  }

  /** Starts over for this account, null when signed out */
  follow(account: string | null) {
    this.#session++;
    this.#account = account;
    this.last = null;
    this.other = null;
    this.#allowed = false;
    this.#stop();
    this.#stopWaiting();
    this.sync();
  }

  /** The user wants the data of the other account in this one */
  accept = () => {
    this.other = null;
    this.#allowed = true;
    this.sync();
  };

  /** After a change. Joins changes that come right after each other, and a change that can wait never delays one that can't. */
  soon(later = false) {
    if (later && this.#waiting && !this.#waiting.later) return;
    this.#stopWaiting();
    this.#waiting = { timer: setTimeout(this.sync, later ? LATER : SOON), later };
  }

  /** Before Android freezes the app */
  hurry() {
    if (this.#waiting) this.sync();
  }

  sync = () => {
    this.#stopWaiting();
    // A refused password stays refused, and trying again makes Nextcloud slow down this phone.
    if (!this.#account || this.other || this.error === "signedOut") return;
    this.running = true;
    // Android can lose the answer while the app is in the background.
    this.#check ??= setInterval(() => this.#read(syncStatus), CHECK);
    this.#read(this.#allowed ? syncNow : this.#askFirst);
  };

  #askFirst = async () => {
    const session = this.#session;
    const other = await otherAccount();
    if (session !== this.#session) return syncStatus();
    this.other = other;
    this.#allowed = !other;
    return other ? syncStatus() : syncNow();
  };

  async #read(ask: () => Promise<SyncStatus>) {
    const session = this.#session;
    let status: SyncStatus;
    try {
      status = await ask();
    } catch (error) {
      console.error(error);
      const lastError = (error as SyncError) in SYNC_ERRORS ? (error as SyncError) : "storage";
      status = { running: false, lastSuccess: null, lastError, skipped: 0 };
    }
    if (session !== this.#session || status.running) return;
    this.last = status;
    this.#stop();
  }

  #stopWaiting() {
    clearTimeout(this.#waiting?.timer);
    this.#waiting = null;
  }

  #stop() {
    this.running = false;
    clearInterval(this.#check);
    this.#check = undefined;
  }
}

export const currentSync = new CurrentSync();
