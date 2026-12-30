# nextcloud-fitness

[![CI](https://github.com/arsalan-anwari/nextcloud-fitness/actions/workflows/ci.yml/badge.svg)](https://github.com/arsalan-anwari/nextcloud-fitness/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/arsalan-anwari/nextcloud-fitness)](https://github.com/arsalan-anwari/nextcloud-fitness/releases/latest)
[![license](https://img.shields.io/github/license/arsalan-anwari/nextcloud-fitness)](LICENSE)
[![Plans](https://img.shields.io/badge/plans-fitness--plans-1a1b27?logo=huggingface&logoColor=white)](https://huggingface.co/datasets/arsalan-anwari/fitness-plans)

Track your weight and follow your workouts on Android, and keep the data on your own
Nextcloud.

**[Download the APK](https://arsalan-anwari.github.io/nextcloud-fitness/)**

| Light | Dark |
| --- | --- |
| <img src="packaging/repo/html/showcase.gif" width="300" alt="The home screen, a workout, the weight chart, the exercises and the workout plans, in the light theme"> | <img src="packaging/repo/html/showcase-dark.gif" width="300" alt="The same screens in the dark theme"> |

## Features

- **Workouts:** Home shows whether today is a rest day or a workout day. Tick off each set,
  and a timer vibrates and plays a soft sound when your rest is over, also with the screen off.
- **Plans:** follow a plan from the [public library](https://huggingface.co/datasets/arsalan-anwari/fitness-plans),
  change it, or build your own for the days you train.
- **132 exercises:** each with an animated drawing, steps, common mistakes and a video. Tap a
  muscle on the body to find them.
- **Measurements:** weight, waist, other body sizes and body fat, with charts.
- **Goals:** set a goal to cut, gain or maintain, and see whether you are on track.
- **Your data:** works offline. Connect your Nextcloud to sync, stored as
  [Open mHealth](https://www.openmhealth.org) JSON in your own files. There are no ads and no tracking.

You enter everything by hand, in kilograms and centimeters. The app does not read sensors or
Bluetooth devices.

## Installing

You need a 64-bit ARM phone with Android 7 or newer.

1. Get the APK from the [download page](https://arsalan-anwari.github.io/nextcloud-fitness/)
   or from [Releases](https://github.com/arsalan-anwari/nextcloud-fitness/releases).
2. Open it on your phone and allow the install when Android asks.
3. To sync, open Settings in the app and connect your Nextcloud. This is optional.

The app does not update itself. Install a newer APK over the old one, your data stays.

The app connects to your own Nextcloud, to Hugging Face for plans and exercises, and to YouTube
when you tap a video.

## Development

Needs Node 24, Rust and [just](https://just.systems). On Linux, Tauri also needs its
[system libraries](https://v2.tauri.app/start/prerequisites/#linux); on NixOS the
recipes fetch them.

```sh
just setup
just dev      # in the browser at http://localhost:1420
just check
just test
just test-sync # the sync against a real Nextcloud, needs Docker
```

Run `just` to see every recipe. How the pieces fit together is described in
[docs/architecture.md](docs/architecture.md).

`just apk-debug` builds a debug APK and `just apk-install` puts it on a phone connected
over USB with [USB debugging](https://developer.android.com/studio/debug/dev-options) on.
On NixOS the first build downloads a few GB, and running it accepts the
[Android SDK licence](https://developer.android.com/studio/terms). Elsewhere, first
install what Tauri needs for
[Android](https://v2.tauri.app/start/prerequisites/#android), with the NDK version from
[release.yml](.github/workflows/release.yml).

GitHub Actions can build an APK too: `just apk` starts a test build and
`just apk-download` fetches it.

Plans and the exercise list live in the Hugging Face dataset. To work on them, download
it into `data/`, then use `just validate` and `just catalog`. This needs
[check-jsonschema](https://check-jsonschema.readthedocs.io) and `jq`. `just videos` reports
videos that no longer play. `just publish` refuses a changed plan without a higher version,
and a published exercise that was removed or renamed.

```sh
hf download arsalan-anwari/fitness-plans --repo-type dataset --local-dir data
```

The app ships a copy of the exercise list and two drawings per exercise, the start and end
pose. After changing `data/exercises.json`, run `just exercises` to refresh both. This
needs `curl` and `jq`.

## Releasing

1. Set the version with `npm version --no-git-tag-version` and add its entry to `CHANGELOG.md`.
2. Push a matching tag, such as `v1.0.0`. The workflow attaches the signed APK to
   a new GitHub release. The download page always links to the newest one.

## License

[Apache 2.0](LICENSE). Plans in the library are CC BY-SA 4.0. The exercise
drawings are CC BY-SA 4.0 too, see their
[attribution](public/exercise-drawings/ATTRIBUTION.md). The body map artwork is
[MIT](public/licenses/react-native-body-highlighter.txt). The app lists the licences of its
libraries under Settings, Credits and licences.

This is an independent project, not affiliated with or endorsed by Nextcloud GmbH.
