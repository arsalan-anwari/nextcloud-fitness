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

Needs Node 24 and Rust.

```sh
npm install
npm run dev      # in the browser at http://localhost:1420
npm run check
npm test
```

APKs are built by GitHub Actions. To get a test build, run the `release` workflow
by hand and download its `apk` artifact. How the pieces fit together is described
in [docs/architecture.md](docs/architecture.md).

## Releasing

1. Set the version in `package.json` and add its entry to `CHANGELOG.md`.
2. Push a matching tag, such as `v0.1.0`. The workflow attaches the signed APK to
   a new GitHub release.

## License

[Apache 2.0](LICENSE). Plans in the library are CC BY-SA 4.0.

This is an independent project, not affiliated with or endorsed by Nextcloud GmbH.
