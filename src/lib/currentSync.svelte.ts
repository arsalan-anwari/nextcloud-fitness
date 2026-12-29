import { createSubscriber } from "svelte/reactivity";
import { formatAgo } from "./format";
import { NEEDS_USER, SYNC_ERRORS, syncNow, syncStatus, type SyncStatus } from "./sync";

const JOIN_CHANGES = 1000;
const CHECK = 2000;

/** One copy for all screens, because a sync belongs to the account and not to a screen */
export class CurrentSync {
  running = $state(false);
  /** Of the last sync that finished with this account. Before that, Rust can still give the old one. */
  last = $state.raw<SyncStatus | null>(null);
  #account: string | null = null;
  #session = 0;
  #changed?: ReturnType<typeof setTimeout>;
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
    this.#stop();
    clearTimeout(this.#changed);
    this.sync();
  }

  /** Joins changes that come right after each other */
  soon() {
    clearTimeout(this.#changed);
    this.#changed = setTimeout(this.sync, JOIN_CHANGES);
  }

  sync = () => {
    // A refused password stays refused, and trying again makes Nextcloud slow down this phone.
    if (!this.#account || this.error === "signedOut") return;
    this.running = true;
    // Android can lose the answer while the app is in the background.
    this.#check ??= setInterval(() => this.#read(syncStatus), CHECK);
    this.#read(syncNow);
  };

  async #read(ask: () => Promise<SyncStatus>) {
    const session = this.#session;
    let status: SyncStatus;
    try {
      status = await ask();
    } catch (error) {
      console.error(error);
      status = { running: false, lastSuccess: null, lastError: "storage", skipped: 0 };
    }
    if (session !== this.#session || status.running) return;
    this.last = status;
    this.#stop();
  }

  #stop() {
    this.running = false;
    clearInterval(this.#check);
    this.#check = undefined;
  }
}

export const currentSync = new CurrentSync();
