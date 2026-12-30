#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."

commit=aac599224bb9780305239607ef98540b7e0ce389
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
mkdir "$work/source" "$work/drawings"

ids=$(jq -r '.exercises[].id | if test("^[a-z0-9]+(-[a-z0-9]+)*$") then . else error("bad id \(.)") end' src/lib/exercises/exercises.json)
curl -fsSL "https://codeload.github.com/bryllim/workout-guide/tar.gz/$commit" | tar -xz -C "$work/source" --strip-components=1

for id in $ids; do
    assets="$work/source/packages/workout-guide/assets/$id"
    if [ ! -d "$assets" ]; then
        echo "$id is not in the source, it needs its own drawing" >&2
        continue
    fi
    mkdir "$work/drawings/$id"
    start=1 end=3
    case $id in
        # the other frames show a barbell
        ab-wheel) start=2 end=2 ;;
        # a hold has no movement, and the other frames show another position
        plank | side-plank | hollow-body-hold) end=1 ;;
        # frame 3 has the same leg forward as frame 1
        mountain-climber) end=2 ;;
        # frame 3 has very faint lines, and its arms hang too low
        cable-lateral-raise) start=2 end=1 ;;
        # the bar hardly moves between frames 1 and 3
        wrist-curl) start=2 end=1 ;;
    esac
    cp "$assets/frame-$start.svg" "$work/drawings/$id/start.svg"
    cp "$assets/frame-$end.svg" "$work/drawings/$id/end.svg"
done

# whole-unit precision halves the size again but visibly bends the outlines
npx --yes svgo@4.1.0 --quiet --recursive --multipass --precision 1 --folder "$work/drawings"
cp -r "$work/drawings/." public/exercise-drawings/
