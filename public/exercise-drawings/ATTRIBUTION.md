# Exercise drawings

The SVG files in this folder are licensed under
[CC BY-SA 4.0](https://creativecommons.org/licenses/by-sa/4.0/), not under the
Apache 2.0 license of the app.

They come from [Workout Guide](https://github.com/bryllim/workout-guide/tree/aac599224bb9780305239607ef98540b7e0ce389),
Copyright (c) 2026 [Bryl Lim](https://bryllim.com), which is based on artwork from
[Everkinetic](https://github.com/everkinetic/data), also CC BY-SA 4.0. The source of
each frame is listed in its
[manifest](https://github.com/bryllim/workout-guide/blob/aac599224bb9780305239607ef98540b7e0ce389/packages/workout-guide/manifest.json).

Changes made for Nextcloud Fitness:

- Only the exercises the app supports are included, and the files are renamed.
- Only the start and end pose (frames 1 and 3) are used. The ab wheel rollout uses only frame 2,
  because its other frames show a barbell. The plank, side plank and hollow body hold use only
  frame 1, and the mountain climber, cable lateral raise and wrist curl use frames 1 and 2.
- The paths are simplified and rounded to one decimal with SVGO to make the files smaller.
- The app fades between the two poses, in the colours of its theme.

The changed files are shared under the same CC BY-SA 4.0 license.
