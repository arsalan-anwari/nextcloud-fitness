const REPO = "https://huggingface.co/datasets/arsalan-anwari/fitness-plans/resolve/main";

export interface PlanSummary {
  id: string;
  version: number;
  title: string;
  summary: string;
  level: "beginner" | "intermediate" | "advanced";
  weeks: number;
  days_per_week: number;
  path: string;
}

const LEVELS = ["beginner", "intermediate", "advanced"];
const SLUG = /^[a-z0-9]+(-[a-z0-9]+)*$/;

function isPlanSummary(value: unknown): value is PlanSummary {
  if (typeof value !== "object" || value === null) return false;
  const plan = value as Record<string, unknown>;
  return (
    typeof plan.id === "string" &&
    SLUG.test(plan.id) &&
    Number.isInteger(plan.version) &&
    typeof plan.title === "string" &&
    typeof plan.summary === "string" &&
    LEVELS.includes(plan.level as string) &&
    Number.isInteger(plan.weeks) &&
    Number.isInteger(plan.days_per_week) &&
    plan.path === `plans/${plan.id}/plan.json`
  );
}

export function parseCatalog(data: unknown): PlanSummary[] {
  const catalog = data as { schema?: unknown; plans?: unknown } | null;
  if (catalog?.schema !== 1 || !Array.isArray(catalog.plans)) {
    throw new Error("unsupported plan catalog");
  }
  return catalog.plans.filter(isPlanSummary);
}

export async function fetchCatalog(): Promise<PlanSummary[]> {
  const response = await fetch(`${REPO}/catalog.json`);
  if (!response.ok) throw new Error(`plan catalog returned ${response.status}`);
  return parseCatalog(await response.json());
}
