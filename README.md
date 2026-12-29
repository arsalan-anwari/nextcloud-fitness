# nextcloud-fitness

[![CI](https://github.com/arsalan-anwari/nextcloud-fitness/actions/workflows/ci.yml/badge.svg)](https://github.com/arsalan-anwari/nextcloud-fitness/actions/workflows/ci.yml)
[![license](https://img.shields.io/github/license/arsalan-anwari/nextcloud-fitness)](LICENSE)
[![Plans](https://img.shields.io/badge/plans-fitness--plans-1a1b27?logo=huggingface&logoColor=white)](https://huggingface.co/datasets/arsalan-anwari/fitness-plans)

An open source fitness tracker for Android. Log your weight and measurements,
follow a workout plan, and keep the data on your own Nextcloud.

**Status: early development.** The project builds, but there is no release yet.

## Planned

- Daily weight, waist and body measurements, with charts to follow a cut or a gain
- Sync to your own Nextcloud, stored as Open mHealth JSON
- Workout plans from a [public library](https://huggingface.co/datasets/arsalan-anwari/fitness-plans), or your own
- An animated drawing, instructions and a short video per exercise
- Rest timers that vibrate and play a quiet sound

Everything is entered by hand. There is no sensor or Bluetooth support.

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

1. Set the version in `package.json` and add its entry to `CHANGELOG.md`.
2. Push a matching tag, such as `v0.1.0`. The workflow attaches the signed APK to
   a new GitHub release.

## License

[Apache 2.0](LICENSE). Plans in the library are CC BY-SA 4.0. The exercise
drawings are CC BY-SA 4.0 too, see their
[attribution](public/exercise-drawings/ATTRIBUTION.md). The body map artwork is
[MIT](public/licenses/react-native-body-highlighter.txt). The app lists the licences of its
libraries under Settings, Credits and licences.

This is an independent project, not affiliated with or endorsed by Nextcloud GmbH.
