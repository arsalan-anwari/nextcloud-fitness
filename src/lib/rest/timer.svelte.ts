import { invoke, isTauri } from "@tauri-apps/api/core";
import { createSubscriber } from "svelte/reactivity";

const END = "rest-ends-at";
const ALERTS = "rest-alerts";

export function formatRest(seconds: number) {
  return `${Math.floor(seconds / 60)}:${String(seconds % 60).padStart(2, "0")}`;
}

export class RestTimer {
  #endsAt = $state(Number(localStorage.getItem(END)));
  #alerts = $state.raw<{ sound: boolean; vibration: boolean }>(
    JSON.parse(localStorage.getItem(ALERTS) ?? '{"sound":true,"vibration":true}')
  );
  #everyTick = createSubscriber((update) => {
    const interval = setInterval(update, 250);
    return () => clearInterval(interval);
  });

  /** 0 when no timer is running */
  get secondsLeft() {
    const left = Math.ceil((this.#endsAt - Date.now()) / 1000);
    if (left <= 0) return 0;
    this.#everyTick();
    return left;
  }

  get sound() {
    return this.#alerts.sound;
  }

  set sound(sound: boolean) {
    this.#setAlerts({ ...this.#alerts, sound });
  }

  get vibration() {
    return this.#alerts.vibration;
  }

  set vibration(vibration: boolean) {
    this.#setAlerts({ ...this.#alerts, vibration });
  }

  /** Replaces a running timer */
  start(seconds: number) {
    if (seconds > 0) this.#run(Date.now() + seconds * 1000);
    else this.skip();
  }

  addTime() {
    if (this.secondsLeft > 0) this.#run(this.#endsAt + 15_000);
  }

  skip() {
    this.#endsAt = 0;
    localStorage.removeItem(END);
    callAndroid("stop");
  }

  #run(endsAt: number) {
    this.#endsAt = endsAt;
    localStorage.setItem(END, String(endsAt));
    callAndroid("start", { endsAt, ...this.#alerts });
  }

  #setAlerts(alerts: { sound: boolean; vibration: boolean }) {
    this.#alerts = alerts;
    localStorage.setItem(ALERTS, JSON.stringify(alerts));
    if (this.secondsLeft > 0) this.#run(this.#endsAt);
  }
}

function callAndroid(command: string, args?: Record<string, unknown>) {
  if (!isTauri() || !navigator.userAgent.includes("Android")) return;
  invoke(`plugin:rest-timer|${command}`, args).catch(console.error);
}

export const restTimer = new RestTimer();
