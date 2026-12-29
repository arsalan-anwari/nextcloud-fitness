# NixOS has no system-wide webkit headers, so native commands run in a nix-shell there
native := if path_exists("/run/current-system/nixos-version") == "true" { "nix-shell -p pkg-config webkitgtk_4_1 gtk3 check-jsonschema --run" } else { "sh -c" }
android := if path_exists("/run/current-system/nixos-version") == "true" { "nix-shell android-shell.nix --run" } else { "sh -c" }

_default:
    @just --list --unsorted

# Install the npm packages
setup:
    npm ci --no-audit --no-fund

# Run the app in the browser at http://localhost:1420
dev:
    npm run dev

# Format the Rust code
fmt:
    cd src-tauri && cargo fmt

# Type check and lint everything
[parallel]
check: check-web check-rust

# Run all tests
[parallel]
test: test-web test-rust

# Run everything CI runs
ci: check test build

# Build the frontend into dist/
build:
    npm run build

# Build a debug APK on this machine
apk-debug:
    {{ android }} 'npx tauri android init --skip-targets-install && cp -R src-tauri/icons/android/. src-tauri/gen/android/app/src/main/res/ && npx tauri android build --debug --apk --target aarch64'

# Install the debug APK on a phone connected over USB
apk-install:
    {{ android }} 'adb install -r src-tauri/gen/android/app/build/outputs/apk/universal/debug/app-universal-debug.apk'

# Run a Nextcloud for debug builds on the phone: http://127.0.0.1:8088, user test, password fitness-test-2026
nextcloud-dev:
    docker start fitness-nextcloud 2>/dev/null || docker run -d --name fitness-nextcloud --memory 1g -p 127.0.0.1:8088:80 -e SQLITE_DATABASE=nextcloud -e NEXTCLOUD_ADMIN_USER=test -e NEXTCLOUD_ADMIN_PASSWORD=fitness-test-2026 -e NEXTCLOUD_TRUSTED_DOMAINS=127.0.0.1:8088 nextcloud:apache
    {{ android }} 'adb reverse tcp:8088 tcp:8088'

# Build a test APK on GitHub from the pushed main branch
apk:
    gh workflow run release.yml --ref main
    @echo "Follow it with 'gh run watch', then run 'just apk-download'"

# Download the newest APK built on GitHub into apk/
apk-download:
    rm -rf apk
    gh run download "$(gh run list --workflow release.yml --status success --limit 1 --json databaseId --jq '.[0].databaseId')" --name apk --dir apk

# Check every plan against the schema and the exercise list
validate:
    {{ native }} 'check-jsonschema --schemafile data/schema/plan.schema.json data/plans/*/plan.json'
    @for plan in data/plans/*/plan.json; do \
        jq -e --slurpfile list data/exercises.json --arg path "$plan" ' \
            ([$list[0].exercises[].id, .exercises[]?.id]) as $known \
            | [.schedule[].days[].items[]] as $items \
            | ([$items[].exercise] - $known | unique | map("unknown exercise \(.)")) \
            + [$items[] | select(.reps_max <= .reps and .reps_max or .seconds_max <= .seconds and .seconds_max) | "bad range for \(.exercise)"] \
            + [select($path != "data/plans/\(.id)/plan.json") | "id \(.id) does not match its folder"] \
            | if . == [] then "ok" else ("\($path): \(join(", "))\n" | halt_error) end' "$plan" >/dev/null || exit 1; \
    done

# Generate data/catalog.json from the plans
catalog: validate
    jq -s '{schema: 1, plans: map({id, version, title, summary, level, weeks, days_per_week, path: "plans/\(.id)/plan.json"})}' data/plans/*/plan.json > data/catalog.json

# Refresh the shipped exercise list from data/ and import its drawings
exercises:
    cp data/exercises.json src/lib/exercises/exercises.json
    scripts/import-drawings.sh

# Upload the plans and exercises to Hugging Face
[confirm("Publish data/ to the public Hugging Face dataset? [y/N]")]
publish: catalog
    hf upload arsalan-anwari/fitness-plans data . --repo-type dataset --include "*.json" --include "*.svg" --include "*.webp" --include "README.md"

[private]
check-web:
    npm run check

[private]
check-rust: _dist
    cd src-tauri && cargo fmt --check
    {{ native }} 'cd src-tauri && cargo clippy --locked --all-targets -- -D warnings'

[private]
test-web:
    npm test

[private]
test-rust: _dist
    {{ native }} 'cd src-tauri && cargo test --locked'

# tauri embeds the frontend at compile time
_dist:
    mkdir -p dist
