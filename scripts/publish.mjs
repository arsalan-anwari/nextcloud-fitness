import { createHash } from "node:crypto";
import { existsSync, globSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { basename, dirname, join } from "node:path";
import { isDeepStrictEqual } from "node:util";

const PUBLISHED = "https://huggingface.co/datasets/arsalan-anwari/fitness-plans/resolve/main/";

const read = (path) => JSON.parse(readFileSync(path, "utf8"));
const plans = () => globSync("data/plans/*/plan.json").sort();

/** What belongs in the plan's list of assets */
export function listAssets(folder) {
  if (!existsSync(folder)) return [];
  return readdirSync(folder)
    .sort()
    .map((name) => {
      const file = readFileSync(join(folder, name));
      return { path: `assets/${name}`, sha256: createHash("sha256").update(file).digest("hex"), size: file.length };
    });
}

/** The published version is null for something new */
export function planProblems(plan, published) {
  if (!published || plan.version > published.version || isDeepStrictEqual(plan, published)) return [];
  return [`${plan.id} changed, raise its version above ${published.version}`];
}

export function exerciseProblems({ exercises }, published) {
  const ids = new Set(exercises.map(({ id }) => id));
  return published.exercises
    .filter(({ id }) => !ids.has(id))
    .map(({ id }) => `exercise ${id} is published, so it can't be removed or renamed`);
}

function fillAssets() {
  for (const path of plans()) {
    const plan = read(path);
    const assets = listAssets(join(dirname(path), "assets"));
    if (isDeepStrictEqual(plan.assets ?? [], assets)) continue;
    writeFileSync(path, `${JSON.stringify({ ...plan, assets }, null, 2)}\n`);
    console.log(`updated the assets of ${path}`);
  }
}

async function getPublished(path) {
  const response = await fetch(PUBLISHED + path, { cache: "no-store" });
  if (response.status === 404) return null;
  if (!response.ok) throw new Error(`${response.status} for ${response.url}`);
  return response.json();
}

async function compare() {
  const published = await getPublished("exercises.json");
  if (!published) throw new Error("the published exercises.json is gone");
  const problems = exerciseProblems(read("data/exercises.json"), published);
  for (const path of plans()) {
    problems.push(...planProblems(read(path), await getPublished(`plans/${basename(dirname(path))}/plan.json`)));
  }
  return problems;
}

/** YouTube answers 200 only for a video that exists and may be played in other apps */
async function checkVideos() {
  const listed = [read("data/exercises.json"), ...plans().map(read)].flatMap(({ exercises = [] }) => exercises);
  const videos = listed.filter(({ youtube_id }) => youtube_id);
  const problems = [];
  const next = videos.values();
  const work = async () => {
    for (const { id, youtube_id } of next) {
      const url = `https://www.youtube.com/watch?v=${youtube_id}`;
      const { status } = await fetch(`https://www.youtube.com/oembed?${new URLSearchParams({ url, format: "json" })}`);
      if (status !== 200) problems.push(`the video of ${id} does not play in the app (${status}): ${url}`);
    }
  };
  await Promise.all(Array.from({ length: 8 }, work));
  console.log(`checked ${videos.length} videos`);
  return problems;
}

if (import.meta.main) {
  const [command] = process.argv.slice(2);
  const problems = await { assets: fillAssets, compare, videos: checkVideos }[command]();
  for (const problem of problems ?? []) console.error(problem);
  if (problems?.length) process.exitCode = 1;
}
