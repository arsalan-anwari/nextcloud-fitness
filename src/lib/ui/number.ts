export interface NumberLimits {
  min: number;
  max: number;
  decimals: number;
}

function round(value: number, decimals: number) {
  const factor = 10 ** decimals;
  return Math.round(value * factor) / factor;
}

export function readNumber(text: string, { min, max, decimals }: NumberLimits) {
  const trimmed = text.trim();
  if (trimmed === "") return { value: null, error: "" };
  const isNumber = /^(\d+([.,]\d*)?|[.,]\d+)$/.test(trimmed);
  const value = isNumber ? round(Number(trimmed.replace(",", ".")), decimals) : NaN;
  if (value >= min && value <= max) return { value, error: "" };
  return { value: null, error: `Enter a number from ${min} to ${max}` };
}

export function stepNumber(value: number | null, change: number, { min, max, decimals }: NumberLimits) {
  return Math.min(max, Math.max(min, round((value ?? min) + change, decimals)));
}
