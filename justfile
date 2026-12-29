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

# Test the sync against a real Nextcloud in Docker, which is removed afterwards
test-sync: _dist
    #!/usr/bin/env bash
    set -euo pipefail
    export NEXTCLOUD_ADMIN_PASSWORD="$(head -c 24 /dev/urandom | base64)"
    export OC_PASS="$NEXTCLOUD_ADMIN_PASSWORD" NC_PASS="$NEXTCLOUD_ADMIN_PASSWORD"
    # In memory, because Nextcloud waits for the disk several times for every file
    docker run --detach --name fitness-sync-test --memory 1g --publish 127.0.0.1:8089:80 \
        --tmpfs /var/www/html/data:uid=33,gid=33,mode=0770 \
        --env SQLITE_DATABASE=nextcloud --env NEXTCLOUD_ADMIN_USER=admin --env NEXTCLOUD_ADMIN_PASSWORD \
        nextcloud:apache >/dev/null
    trap 'docker rm --force --volumes fitness-sync-test >/dev/null' EXIT
    occ() { docker exec --user www-data --env OC_PASS --env NC_PASS fitness-sync-test php occ "$@"; }
    for _ in {1..90}; do
        curl --silent http://127.0.0.1:8089/status.php | grep -q '"installed":true' && break
        sleep 2
    done
    for user in "two words" me@example.com; do
        occ user:add --password-from-env "$user" >/dev/null
        token="$(occ user:auth-tokens:add --password-from-env "$user" | tail -n 1)"
        SYNC_TEST_TOKENS="${SYNC_TEST_TOKENS:+$SYNC_TEST_TOKENS }$token"
    done
    export SYNC_TEST_TOKENS
    {{ native }} 'cd src-tauri && cargo test --locked sync:: -- --ignored --test-threads 1 --nocapture'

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
            + ([.exercises[]?.frames[]] - [.assets[]?.path] | unique | map("missing drawing \(.)")) \
            + [select($path != "data/plans/\(.id)/plan.json") | "id \(.id) does not match its folder"] \
            | if . == [] then "ok" else ("\($path): \(join(", "))\n" | halt_error) end' "$plan" >/dev/null || exit 1; \
    done

# Fill in the size and hash of every drawing, and generate data/catalog.json
catalog: _assets validate
    jq -s '{schema: 1, plans: map({id, version, title, summary, level, weeks, days_per_week, path: "plans/\(.id)/plan.json"})}' data/plans/*/plan.json > data/catalog.json

# Refresh the shipped exercise list from data/ and import its drawings
exercises:
    cp data/exercises.json src/lib/exercises/exercises.json
    scripts/import-drawings.sh

# Report exercise videos that are gone or do not play in other apps
videos:
    node scripts/publish.mjs videos

# Upload the plans and exercises to Hugging Face
[confirm("Publish data/ to the public Hugging Face dataset? [y/N]")]
publish: catalog
    node scripts/publish.mjs compare
    hf upload arsalan-anwari/fitness-plans data . --repo-type dataset --include "*.json" --include "*.svg" --include "*.webp" --include "README.md"

[private]
_assets:
    node scripts/publish.mjs assets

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
