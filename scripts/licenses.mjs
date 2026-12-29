import { execFileSync } from "node:child_process";
import { globSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";

const LIST = "dist/licenses.json";
const APACHE = "Apache-2.0";

/** Android libraries by the start of their group. All use Apache-2.0. */
const ANDROID = {
  "androidx.": "AndroidX",
  "com.google.android.material": "Material Components for Android",
  "com.fasterxml.jackson.": "Jackson"
};

const read = (path) => readFileSync(path, "utf8").trim();

const readAll = (dir, pattern) =>
  readdirSync(dir, { withFileTypes: true })
    .filter((file) => file.isFile() && pattern.test(file.name))
    .map((file) => read(join(dir, file.name)))
    .join("\n\n");

/** One Apache-2.0 text covers every library that offers it, the others need their own copyright line */
export function chooseLicence(expression) {
  const licence = expression.replaceAll(/\s*\/\s*/g, " OR ");
  return licence.includes(APACHE) && !licence.includes(" AND ") ? APACHE : licence;
}

/** The crates that end up in the app: no build tools, tests or macros */
export function shippedCrates({ packages, resolve }) {
  const crates = new Map(packages.map((crate) => [crate.id, crate]));
  const nodes = new Map(resolve.nodes.map((node) => [node.id, node]));
  const found = new Set();
  const visit = (id) => {
    if (found.has(id) || crates.get(id).targets.some(({ kind }) => kind.includes("proc-macro"))) return;
    found.add(id);
    for (const { pkg, dep_kinds } of nodes.get(id).deps) {
      if (dep_kinds.some(({ kind }) => kind === null)) visit(pkg);
    }
  };
  visit(resolve.root);
  return [...found].map((id) => crates.get(id)).filter(({ source }) => source);
}

/** Libraries with the same licence and text share one entry */
export function groupLicences(libraries) {
  const licences = {};
  for (const { name, licence, text } of libraries.toSorted((a, b) => a.name.localeCompare(b.name))) {
    const group = (licences[licence] ??= []);
    const same = group.find((entry) => entry.text === text);
    if (same) same.names.push(name);
    else group.push({ names: [name], text });
  }
  const size = ({ entries }) => entries.flatMap(({ names }) => names).length;
  return Object.entries(licences)
    .map(([licence, entries]) => ({ licence, entries }))
    .sort((a, b) => size(b) - size(a));
}

function rustLibraries(crates) {
  return crates.map(({ name, version, license, manifest_path }) => {
    const licence = chooseLicence(license);
    const files = licence === APACHE ? /^(notice|copyright|licen[cs]e-third-party)/i : /^(licen[cs]e|copying|unlicense)/i;
    const text = readAll(dirname(manifest_path), files);
    const source = licence.includes("MPL") ? `, source: crates.io/crates/${name}/${version}` : "";
    return { name: `${name} ${version}${source}`, licence, text };
  });
}

function webLibraries() {
  const { version, license } = JSON.parse(read("node_modules/tailwindcss/package.json"));
  // Vite lists what JavaScript imports, and Tailwind only adds CSS
  const tailwind = { name: "tailwindcss", version, identifier: license, text: read("node_modules/tailwindcss/LICENSE") };
  return [...JSON.parse(read(LIST)), tailwind].map(({ name, version, identifier, text }) => {
    const licence = chooseLicence(identifier ?? (/^MIT License/.test(text) ? "MIT" : "Other"));
    return { name: `${name} ${version}`, licence, text: licence === APACHE ? "" : text };
  });
}

function androidLibraries(crates) {
  const files = [
    ...crates.flatMap(({ manifest_path }) => globSync(join(dirname(manifest_path), "{,mobile/}android/build.gradle.kts"))),
    ...globSync("src-tauri/{plugins/*/android,gen/android/app}/build.gradle.kts")
  ];
  for (const [, library] of files.flatMap((file) => [...read(file).matchAll(/^\s*implementation\("(.+?)"\)/gm)])) {
    if (!Object.keys(ANDROID).some((group) => library.startsWith(group))) {
      throw new Error(`${library} is new: check its licence and add it to scripts/licenses.mjs`);
    }
  }
  const names = [...Object.values(ANDROID), "Kotlin standard library", "kotlinx.coroutines"];
  return [
    ...names.map((name) => ({ name, licence: APACHE, text: "" })),
    { name: "Jackson", licence: APACHE, text: read("public/licenses/jackson.txt") }
  ];
}

if (import.meta.main) {
  const metadata = execFileSync(
    "cargo",
    ["metadata", "--locked", "--format-version=1", "--filter-platform=aarch64-linux-android"],
    { cwd: "src-tauri", encoding: "utf8", maxBuffer: 2 ** 28, stdio: ["ignore", "pipe", "inherit"] }
  );
  const crates = shippedCrates(JSON.parse(metadata));
  const licences = groupLicences([
    ...androidLibraries(crates),
    { name: "Rust standard library", licence: APACHE, text: "" },
    ...webLibraries(),
    ...rustLibraries(crates)
  ]);
  licences.find(({ licence }) => licence === APACHE).entries.find(({ text }) => !text).text = read("LICENSE");
  for (const { licence, entries } of licences) {
    if (!entries.some(({ text }) => text)) throw new Error(`no text for ${licence}`);
  }
  writeFileSync(LIST, JSON.stringify(licences));
}
