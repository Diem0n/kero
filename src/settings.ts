import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { Store } from "@tauri-apps/plugin-store";

const DEFAULTS = {
  focusMin: 25,
  shortBreakMin: 5,
  longBreakMin: 15,
  sessionsBeforeLongBreak: 4,
  notifyEnabled: true,
  soundEnabled: true,
  autostart: false,
} as const;

type SettingsKey = keyof typeof DEFAULTS;

function fieldEl(key: SettingsKey): HTMLInputElement | HTMLSelectElement {
  return document.getElementById(key) as HTMLInputElement | HTMLSelectElement;
}

function readField(key: SettingsKey): unknown {
  const el = fieldEl(key);
  if (el instanceof HTMLInputElement) {
    if (el.type === "checkbox") return el.checked;
    if (el.type === "number") return Number(el.value);
  }
  return el.value;
}

function writeField(key: SettingsKey, value: unknown): void {
  const el = fieldEl(key);
  if (el instanceof HTMLInputElement && el.type === "checkbox") {
    el.checked = Boolean(value);
  } else {
    el.value = String(value);
  }
}

function beep(): void {
  const ctx = new AudioContext();
  const osc = ctx.createOscillator();
  const gain = ctx.createGain();
  osc.frequency.value = 880;
  gain.gain.setValueAtTime(0.15, ctx.currentTime);
  gain.gain.exponentialRampToValueAtTime(0.0001, ctx.currentTime + 0.3);
  osc.connect(gain).connect(ctx.destination);
  osc.start();
  osc.stop(ctx.currentTime + 0.3);
}

window.addEventListener("DOMContentLoaded", async () => {
  const store = await Store.load("settings.json");
  const keys = Object.keys(DEFAULTS) as SettingsKey[];

  // This window stays alive in the background even while hidden, so it's
  // where phase-end sound playback lives now that there's no widget window.
  await listen("phase-change", async () => {
    if ((await store.get<boolean>("soundEnabled")) ?? true) beep();
  });

  for (const key of keys) {
    const stored = await store.get<unknown>(key);
    writeField(key, stored ?? DEFAULTS[key]);
  }

  const form = document.querySelector<HTMLFormElement>("#settings-form")!;
  form.addEventListener("change", async () => {
    const values = Object.fromEntries(
      keys.map((key) => [key, readField(key)]),
    ) as Record<SettingsKey, unknown>;

    for (const key of keys) {
      await store.set(key, values[key]);
    }
    await store.save();

    const { soundEnabled: _soundEnabled, ...rustSettings } = values;
    await invoke("apply_settings", { settings: rustSettings });
  });
});
