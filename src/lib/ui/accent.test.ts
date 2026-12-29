import { describe, expect, test } from "vitest";
import css from "../../app.css?raw";
import { accentProperties } from "./accent";

type Triple = [number, number, number];
type Variables = Record<string, string>;

const palettes: Record<string, Variables> = {
  "fallback blue": {},
  "tonal blue": palette("#b0c6ff", "#475d92", "#152e60"),
  "tonal yellow": palette("#dcc66e", "#6e5d0e", "#3a3000"),
  "vibrant green": palette("#1ee600", "#0a6e00", "#033900"),
  "vibrant red": palette("#ffb4aa", "#c0000a", "#690003"),
  "expressive pink": palette("#f8b0e7", "#854a7a", "#501b49"),
  monochrome: palette("#c6c6c6", "#5e5e5e", "#303030")
};

const pairs = [
  ["--on-accent", "--accent"],
  ["--ink", "--surface"],
  ["--ink", "--surface-raised"],
  ["--ink-muted", "--surface"],
  ["--ink-muted", "--surface-raised"],
  ["--accent", "--surface"],
  ["--accent", "--surface-raised"]
];

describe.each(Object.entries(palettes))("%s", (_, accent) => {
  const root = /:root \{(.*?)\n\}/s.exec(css)![1];
  const defaults = Object.fromEntries(
    [...root.matchAll(/(--[\w-]+):\s*(.*?);/gs)].map((match) => [match[1], match[2]])
  );
  const variables = { ...defaults, ...accent };

  test.each(["light", "dark"])("keeps text readable in %s", (mode) => {
    for (const [text, background] of pairs) {
      const [low, high] = [text, background]
        .map((name) => luminance(oklab(`var(${name})`, variables, mode === "dark")))
        .sort((a, b) => a - b);
      expect((high + 0.05) / (low + 0.05), `${text} on ${background}`).toBeGreaterThanOrEqual(4.5);
    }
  });
});

function palette(accent1_200: string, accent1_600: string, accent1_800: string): Variables {
  return accentProperties({ accent1_0: "#ffffff", accent1_200, accent1_600, accent1_800 });
}

function oklab(value: string, variables: Variables, dark: boolean): Triple {
  const color = value.trim();
  if (color === "white") return [1, 0, 0];
  if (color.startsWith("#")) return hexToOklab(color);
  const [, name, body] = /^([\w-]+)\((.*)\)$/s.exec(color) ?? [];
  if (name === "var") return oklab(variables[body], variables, dark);
  if (name === "light-dark") return oklab(splitArgs(body)[dark ? 1 : 0], variables, dark);
  if (name === "color-mix") {
    const [, first, second] = splitArgs(body);
    const [, base, percent] = /^(.*) (\d+)%$/s.exec(first.trim())!;
    const a = oklab(base, variables, dark);
    const b = oklab(second, variables, dark);
    return a.map((part, i) => b[i] + ((part - b[i]) * Number(percent)) / 100) as Triple;
  }
  if (name === "oklch") {
    const [lightness, chroma, hue] = body.split(" ").map(Number);
    const angle = (hue * Math.PI) / 180;
    return [lightness, chroma * Math.cos(angle), chroma * Math.sin(angle)];
  }
  throw new Error(`cannot evaluate ${color}`);
}

function splitArgs(body: string): string[] {
  let depth = 0;
  const args = [""];
  for (const char of body) {
    if (char === "(") depth++;
    if (char === ")") depth--;
    if (char === "," && depth === 0) args.push("");
    else args[args.length - 1] += char;
  }
  return args;
}

function hexToOklab(hex: string): Triple {
  const [r, g, b] = [1, 3, 5].map((start) => {
    const channel = parseInt(hex.slice(start, start + 2), 16) / 255;
    return channel <= 0.04045 ? channel / 12.92 : ((channel + 0.055) / 1.055) ** 2.4;
  });
  const l = Math.cbrt(0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b);
  const m = Math.cbrt(0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b);
  const s = Math.cbrt(0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b);
  return [
    0.2104542553 * l + 0.793617785 * m - 0.0040720468 * s,
    1.9779984951 * l - 2.428592205 * m + 0.4505937099 * s,
    0.0259040371 * l + 0.7827717662 * m - 0.808675766 * s
  ];
}

function luminance([lightness, a, b]: Triple): number {
  const l = (lightness + 0.3963377774 * a + 0.2158037573 * b) ** 3;
  const m = (lightness - 0.1055613458 * a - 0.0638541728 * b) ** 3;
  const s = (lightness - 0.0894841775 * a - 1.291485548 * b) ** 3;
  const clamp = (channel: number) => Math.min(1, Math.max(0, channel));
  return (
    0.2126 * clamp(4.0767416621 * l - 3.3077115913 * m + 0.2309699292 * s) +
    0.7152 * clamp(-1.2684380046 * l + 2.6097574011 * m - 0.3413193965 * s) +
    0.0722 * clamp(-0.0041960863 * l - 0.7034186147 * m + 1.707614701 * s)
  );
}
