# Sync file format

How the app stores body measurements, plans and workouts as files, so other apps can read and
write them. The code is in `mhealth.rs` and `records.rs` in `src-tauri/src`. For the folders, see
[Sync](architecture.md#sync). Write only in a folder of your own, named with a random UUID: a
device drops what others put in its folder. A file may be at most 4 MiB.

A file is a JSON array of data points. Each data point is an
[IEEE 1752.1 data point](https://w3id.org/ieee/ieee-1752-schema/data-point-1.0.json): a
`header` that says what it is, and a `body` with the data.

```json
[
  {
    "header": {
      "uuid": "0b6b6a3e-3c39-4f0e-9d0e-4b7c5f1f2a10",
      "schema_id": { "namespace": "nextcloud-fitness", "name": "body-circumference", "version": "1.0" },
      "source_creation_date_time": "2026-12-29T07:01:12.345Z",
      "modality": "self-reported",
      "nextcloud_fitness": {
        "changed_date_time": "2026-12-29T07:01:12.345Z",
        "deleted": false,
        "device_id": "7d4a9f52-58f5-4b57-8a43-0a5c3f1c9b11"
      }
    },
    "body": {
      "body_circumference": { "value": 85.5, "unit": "cm" },
      "body_site": "waist",
      "effective_time_frame": { "date_time": "2026-12-29T08:00:00+01:00" }
    }
  }
]
```

## Measurements

| Data | `schema_id` | Field in `body` | Unit the app writes |
| --- | --- | --- | --- |
| Weight | [`omh:body-weight:3.0`](https://w3id.org/openmhealth/schemas/omh/body-weight-3.0.json) | `body_weight` | `kg` |
| Body fat | [`omh:body-fat-percentage:2.0`](https://w3id.org/openmhealth/schemas/omh/body-fat-percentage-2.0.json) | `body_fat_percentage` | `%` |
| Waist and other sizes | [`nextcloud-fitness:body-circumference:1.0`](schemas/body-circumference-1.0.json) | `body_circumference` | `cm` |

Open mHealth has no schema for body sizes, so that one is our own. Its `body_site` is
`waist`, `hips`, `chest`, `upper arm`, `thigh` or `neck`.

`effective_time_frame.date_time` is the time of the measurement, with the UTC offset of
the place where it was taken.

## Plans and workouts

There is no standard for these, so all schemas are our own, in the namespace `nextcloud-fitness`.
Weights are in kg. A field without a value is left out.

| Data | `schema_id` | File | What makes two of them the same |
| --- | --- | --- | --- |
| Plan | [`workout-plan:1.0`](schemas/workout-plan-1.0.json) | `plans/<id>.json` | `id` |
| Started plan, a round | [`plan-round:1.0`](schemas/plan-round-1.0.json) | `workouts/<month>.json` | `uuid` |
| Set | [`workout-set:1.0`](schemas/workout-set-1.0.json) | `workouts/<month>.json` | `uuid` |
| Finished workout | [`finished-workout:1.0`](schemas/finished-workout-1.0.json) | `workouts/<month>.json` | `uuid` |
| Skipped or swapped exercise | [`workout-change:1.0`](schemas/workout-change-1.0.json) | `workouts/<month>.json` | `round_id`, `week`, `day` and `item` |
| Exercise settings | [`exercise-settings:1.0`](schemas/exercise-settings-1.0.json) | `settings/current.json` | `exercise` |
| Goal | [`weight-goal:1.0`](schemas/weight-goal-1.0.json) | `settings/current.json` | `uuid` |

- The month is the one of `done_at` for a set, and of `source_creation_date_time` for the others.
  The app reads every kind from any of these files.
- The body of a plan is a file in the
  [plan format](https://huggingface.co/datasets/arsalan-anwari/fitness-plans/blob/main/schema/plan.schema.json).
- A body can name a round or plan that is in a file you did not read yet, or that is gone. Keep
  it, the other one can still come.
- For the three kinds without a `uuid` of their own, the header has a version 5 UUID in the URL
  namespace of `nextcloud-fitness:<schema name>:<the fields in the table, joined with />`. The
  app goes by the fields.
- The active round is the one with the latest `source_creation_date_time` of the round itself,
  its sets, also deleted ones, and its finished workouts.
- A plan from the public library keeps its id from there, other plans have a UUID. The library plan
  was edited when `changed_date_time` differs from `source_creation_date_time`. When a newer
  `version` of it wins from such an edited one, the app keeps the edited one as a new plan. Its id
  is a version 5 UUID, so every device makes the same one.
- Drawings of a plan are not in these files.
- A deleted plan comes back when such a time in one of its rounds is later than the deletion.
- Only the goal with the latest change counts. If that one is deleted, there is no goal.

## Edits and deletions

The standards do not cover these, so the header has an extra object, `nextcloud_fitness`,
described by [sync 1.0](schemas/sync-1.0.json). The official schemas allow extra fields.

An entry keeps its `uuid`, or the fields that identify it, for life. Every edit or deletion makes a new version of it, and
different files can hold different versions. To read the data, collect all versions with the
same `uuid` and keep one:

1. The latest `changed_date_time` wins. Compare it as a moment in UTC, cut off to milliseconds.
2. If those are equal, a deleted version wins.
3. If still equal, the greater `device_id` wins, compared as lowercase text.
4. If still equal, one device made two versions in the same millisecond. For a measurement the
   greater value wins, and after that the greater text of the time, the kind and the creation
   time. For the others the greater text of the body wins, as JSON with sorted keys and without
   spaces, and after that the creation time.

The result depends only on the versions, not on the order you read them in, so all devices
end up with the same data.

If the winner has `deleted: true`, the entry is gone. **Do not show or count it.** Its body
still holds the last value, because the official schemas require one.

The times come from the clocks of the devices. If two devices change the same entry while
offline and one clock is wrong, the wrong change can win, but still the same one everywhere.
To keep a slow clock from losing an edit, a new version must always be later than the one it
replaces: use the current time, or the replaced `changed_date_time` plus 1 millisecond if that
is later.

## What the app accepts

A data point that breaks a rule is skipped with an error. The others in the file still count.

- **Extra fields** are ignored, so other apps can add their own. The app does not store them,
  so they are missing from a version the app writes after an edit.
- **No `nextcloud_fitness` object**: the data point counts as never edited, with
  `source_creation_date_time` as its change time and an all-zero device id.
  If the object is there, all three fields must be valid.
- **Schemas**: only the ones in the two tables, in exactly these versions. A plan with an unknown
  field is refused.
- **Units**: every unit the official schemas allow. `Ton` is the US ton of 2000 lb and `gr`
  is a grain. A value in another unit than the app's own is converted and rounded to
  2 decimals. A value in the app's own unit is not rounded.
- **Values** must be numbers in the range the app allows: weight 20 to 500 kg, body fat
  2 to 80%, waist, hips and chest 30 to 300 cm, upper arm 10 to 100 cm, thigh 20 to 150 cm,
  neck 15 to 100 cm.
- **Plans and workouts** must follow their schema.
- **Dates** must follow RFC 3339 with a UTC offset, from the years 1900 to 2199.
- **Single measurements only**: a body with a `descriptive_statistic`, such as an average, or
  with a `time_interval` is refused.
