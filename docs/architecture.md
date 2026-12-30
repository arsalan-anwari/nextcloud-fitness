# Architecture

## Split

| Part | Does |
| --- | --- |
| `src/` (Svelte 5) | Screens, charts, and the UI kit in `src/lib/ui` built on Bits UI |
| `src-tauri/` (Rust) | SQLite, Nextcloud login and sync, plan downloads |
| [fitness-plans](https://huggingface.co/datasets/arsalan-anwari/fitness-plans) | Published plans and their JSON Schema |

The app works fully offline. SQLite is the source the screens read from. Only sync,
the plan library and exercise videos use the network.

The Android project in `src-tauri/gen` is generated and not committed. Native code goes
in a Tauri plugin, not in the generated project: one crate per feature in
`src-tauri/plugins/<name>`, with its Kotlin in `android/`.

## Theme

Every colour derives from `--accent` in `src/app.css`, and light or dark follows the
system. On Android 12 and newer the `system-accent` plugin reads the system palette and
the app replaces `--accent` and `--on-accent` with it. Everywhere else the blue in
`src/app.css` stays.

## Navigation

`src/lib/navigation` keeps a stack of sub screens per tab. A screen is a component in
`src/screens` wrapped in `Screen` from the UI kit. `nav.open(Component, props)` shows it
on top of the tab, `nav.openFullScreen(Component, props)` also hides the tab bar, and
`nav.back()` closes it. The screens below stay mounted, so they keep their state but do
not load their data again by themselves. Measurements and the goal are the exception: every
screen reads the one copy in `src/lib/history.svelte.ts` or `currentGoal.svelte.ts`, so call its
`load()` after a change.

## Rest timer

`restTimer` in `src/lib/rest` keeps the end time and the sound and vibration settings in
`localStorage`, and counts down from the end time, so a restart changes nothing. Android
suspends the web view, so the `rest-timer` plugin sets an exact alarm for the same time.
Its receiver vibrates and posts a notification. The sound belongs to the notification
channel, so the system plays it over the music. Without the notification permission the
receiver plays it itself, which Android 17 and newer mute while the app is in the
background. Silent mode and do not disturb turn off the sound but not the vibration.
In the browser and on the desktop it is only a countdown.

`scripts/rest-sound.py` generates the sound.

## Licences

`npm run build` ends with `scripts/licenses.mjs`, which writes `dist/licenses.json` for the
credits screen. It combines the npm packages that Vite bundled with the crates that
`cargo metadata` finds for the Android build, so it needs `cargo` but compiles nothing. The
file does not exist with `npm run dev`. Where a library offers Apache-2.0, one copy of that text
is enough. The build stops on an Android library the script does not know.

Everything else is credited by hand in `src/screens/Credits.svelte`, with its text in
`public/licenses`. The drawings are CC BY-SA 4.0, so the app may not ship without that credit.
Most icons in `Icon.svelte` come from [Lucide](https://lucide.dev); take new ones from there.

## Sync

Each device writes only to its own folder and reads all of them, so two devices never
write the same file.

```
Fitness/
  <device-uuid>/
    body-weight/2026-12.json
    body-fat-percentage/2026-12.json
    body-circumference/2026-12.json
    workouts/2026-12.json
    plans/<plan-id>.json
    settings/current.json
```

A file is a JSON array of data points. Measurements and workouts have a file per month, so
logging a set does not upload years of them again. A workout file has the started rounds, sets,
finished workouts and skipped or swapped exercises together, because they are read together. A
plan has its own file, since it can be large. The goal and the exercise settings are few and
small, so they share one. Each data point has an IEEE 1752.1 header, the successor of the deprecated Open mHealth header, with
`modality` set to `self-reported`.

| Data | Schema |
| --- | --- |
| Weight | `omh:body-weight:3.0` |
| Body fat | `omh:body-fat-percentage:2.0` |
| Waist and other sizes | `nextcloud-fitness:body-circumference:1.0`, Open mHealth has none |
| Plans, workouts, exercise settings and the goal | own schemas in [`schemas`](schemas), Open mHealth has none |

An edit or deletion of an entry made on another device goes into the editing device's
own folder. When folders disagree about an entry, the latest change wins.
Entries never depend on each other: a set is kept when its round or plan is not there yet.
[sync-format.md](sync-format.md) has the exact rule and the format for other apps.

`src-tauri/src/sync.rs` decides what to read and write, `webdav.rs` makes the requests.
`mhealth.rs` turns measurements into data points and `records.rs` all other tables, with the
same checks as the commands. `sync_now` first reads every folder, also its own, and then uploads
the files with changes:

- **Reading.** Nextcloud changes the ETag of a folder with everything below it, so a sync
  without changes is one request. `sync_remote` keeps the ETag and size of what was read
  completely. A broken or too large file is counted as skipped until it changes, and its good
  entries still count. A file the server does not give is tried again in the next sync. Only
  names the app makes itself are used: a device id, a known folder, and a month or plan id.
- **Merging.** The comparison and the write are one transaction, and the database is never
  locked during a request, so a change made during a sync is safe.
- **Uploading.** `sync_upload` keeps which version of an entry is in which file. An entry that
  moved to another month stays in the old file until the new one is on the server.
- **Overwriting.** A new file is a PUT with `If-None-Match`. For an existing file Nextcloud 35
  writes a PUT in place, and an interrupted one leaves it empty with the same ETag. So the app
  replaces files with the chunked upload API and an `If` header with the ETag. When the file is
  another version, it is read first and then replaced.
- **Another account, or a deleted `Fitness` folder.** ETags are forgotten. The local data stays,
  the phone takes over all of it, also what other phones entered, and uploads it. After signing in
  with another account the app asks first, and nothing syncs until the user agrees. The other
  answer signs out.
- **A reinstalled app** has a new device id. It reads the old folder and never writes to it.

An app may only write in its own folder. What it puts in the folder of another device is read,
but that device drops it from the file at its next upload.

What each phone does when two of them changed the same thing offline:

| What happened | Result |
| --- | --- |
| Both started a plan | The round that was trained in or started last is active. The other sets stay as history |
| Both logged the same set | Both sets are kept, and one can be undone |
| Both finished the workout | It counts once |
| One deleted a plan, the other trained with it later | The plan comes back. Deleted after the last training, it stays deleted, and the sets are kept |
| Both edited a plan | The latest version, as a whole. Two versions of a schedule can't be mixed safely |
| Both skipped or swapped the same exercise, or changed its settings | The latest change |
| Both set, changed or deleted the goal | The latest change to any goal |

`restore_trained_plans` in `workouts.rs` brings a plan back after each file that is read.

After adding a folder to `FOLDERS`, or accepting more in a file, empty `sync_remote` in a
migration. Otherwise files that were read before are skipped. An app that does not know a folder
never touches it.

`src/lib/sync.ts` has the functions and events for the screens. An event only says what to load
again.

`src/lib/currentSync.svelte.ts` syncs when the app opens or comes back, after connecting, and a
second after the last change. A new command that changes synced data has to go through `change` in
`src/lib/change.ts`. Sets, skips, swaps and exercise settings wait ten seconds instead, because
each sync uploads the whole month of workouts. A waiting change is synced at once when the app goes
to the background. `App.svelte` tells it which account is signed in. Until a sync with that account
has finished, `sync_status` can still give the time of the account before it, so the screens do not
show it.

`App.svelte` listens to the events, and also loads everything again when the app comes back, because
Android can lose events. Plans and workouts have no shared copy: a screen that shows them loads
again when `currentSync.workoutsVersion` goes up. The open workout merges what is new in
`Session.refresh`, so typed values and the exercise on the screen stay. When it is not the current
workout any more it says so, and its sets are still saved. The plan builder never reads a plan again.

`just test-sync` runs the same tests against a real Nextcloud in Docker.

## Account

`src-tauri/src/account.rs` signs in with Nextcloud Login Flow v2: it opens the system
browser and polls the server until the user has signed in there. `nextcloud.rs` holds the
requests. It only talks https and never follows a redirect, and the browser page and poll
address must be on the server the user entered.

The `nextcloud-login` plugin keeps the account and app password in one file, encrypted with
an Android Keystore key that is new for every save. The file is left out of backups. When it
cannot be decrypted, the app is signed out. The password is stored as soon as the server
gives it, before the user id is known. Without a user id the account counts as signed out,
and the next `account_status` removes it.

`Accounts::credentials` gives Rust code the server, login and user id. WebDAV paths need the
user id, because the login name can be an e-mail address. The password never goes to the web
view, SQLite or a log. Errors are fixed kinds without text from the server.

Debug builds also accept `http://127.0.0.1`, for the test server of `just nextcloud-dev`. Release
builds refuse it.

`src/lib/currentAccount.svelte.ts` holds the status for all screens. Android can lose the answer
of `startLogin` while the browser is open, so the screens believe `account_status` instead.
The sentence for every error kind is in `src/lib/account.ts`.

## Goal

There is one goal, in the `goal` table and `src/lib/currentGoal.svelte.ts`. `judge` in
`src/lib/goal.ts` compares it with the logged weights:

- It averages the weights per day and fits a straight line through the last 28 days, from the
  start day of the goal on. The slope is the weekly change.
- It needs 4 days with a weight, at least 20 days between the first and the last, and one from
  the last 10 days. With less, one odd day decides the outcome.
- On track is within half the target rate, at most 0.25 kg a week. Maintain is within 2% of the
  target weight.
- The target is reached when the smoothed weight passes it, and stays reached within that 2%.

Any screen opens the goal with `nav.open(Goal, {})`, and `goalText` gives the text for a row.

## Exercises

The app supports a limited set, so each exercise has a drawing, instructions and a
video. The list lives in `exercises.json` in the fitness-plans dataset. The app ships
a copy, works from it offline, and refreshes it when online, so a broken video link is
fixed in the dataset without an app release. It asks for the list when it starts, at most once a
day, and takes over only the videos and texts of exercises it ships. Names, muscles, filters and
drawings need a release. A text that is missing in the dataset stays, a missing video is removed.

An exercise `id` never changes once published, because plans and logs refer to it.
Videos are single YouTube links from several channels, played in the YouTube player.

`ExerciseVideo.svelte` loads YouTube's player in an iframe, only after a tap. YouTube refuses to
play without a `Referer` (error 153), so the iframe sets its `referrerpolicy`. The app talks to the
player with the messages YouTube's own `iframe_api` script sends, so that script never runs in
the app. No answer within 5 seconds after the iframe loaded counts as no connection.

Tauri's web view on Android refuses the full screen of a page, so the app makes the player fill
the window itself and turns it on its side while the phone is upright. Android also opens every
link inside the app's web view: `outside_links` in `src-tauri/src/lib.rs` sends links to other
sites to the browser or the YouTube app, or the page would replace the app.

A drawing is two SVGs in `public/exercise-drawings/<id>/`, `start.svg` and `end.svg`.
`ExerciseDrawing.svelte` fades between them as CSS masks, so they take the theme colour.
A still drawing uses the same image for both. An exercise that is not in the imported
source needs its own drawing in the same style: 512 x 512, one white path each.

Every exercise in `exercises.json` has a `description`, 3 to 6 `steps` and `mistakes`. Any
screen opens the detail screen with `nav.open(ExerciseDetail, { id })`; an id that is not
in the list shows a short message.

`src/lib/body` holds the body map. `muscles.ts` maps every muscle name in the list to
areas on the drawing; a name that lights up nothing, such as Cardio, maps to an empty
list. A plan's own exercise can use a name that is not in the map.

## Plans

`src-tauri/src/library.rs` reads the public plans from Hugging Face. The web view has no access
to it: its own requests would name the phone model, and it can't check a redirect. A request
only has the name of the app in it, no account or device id. `src/lib/plans/catalog.ts` has the
functions for the screens. There are requests only when the user opens the library, looks at or
installs a plan, when drawings are missing, and once a day for the exercise list.

Downloaded files are untrusted:

- Only `huggingface.co` is asked, and `*.hf.co` over https when it redirects to its CDN.
- `plan.rs` applies the rules of the schema to every plan the app stores, so change both
  together. The id and version must be those in the catalog.
- JSON files may be 1 MiB, a drawing 5 MiB, and the drawings of a plan 50 MiB and 200 files.
- A drawing is stored under its SHA-256, so no name from a server is used for a file.
- `get_drawing` gives drawings as data URLs. Use them only in an `img` tag or a CSS mask: there
  a browser runs no scripts in an SVG and loads nothing for it. Never render one as markup.

A plan is saved after all its drawings, so a download that stops halfway installs nothing. The
next start removes drawings that no plan uses. Those of a deleted plan stay for 30 days, because
a sync can bring the plan back. They are in Android's `no_backup` folder, since a backup may not
be larger than 25 MB. Synced plans have no drawings: `fetch_drawings` gets the missing ones from
the library.

An update replaces the plan, except that:

- **A plan the user edited** is first kept as a separate plan, "(my version)". `created_at` and
  `changed_at` of a library plan are equal until someone edits it, and both are synced.
  `Record::own_copy` also does this when the update comes from another phone.
- **A plan with workouts left in the active round** can't be updated. A set belongs to a week,
  day and place in the plan, which can mean another exercise in the new version. An update from
  another phone still arrives, and works like an edit: finished days and sets keep their place.

A plan can define exercises the app does not ship, so new ones need no app release.
The weights and reps a user sets are stored apart from the plan, so a plan update does
not overwrite them.

The screens use `src/lib/plans/library.ts` instead of the commands in `catalog.ts`. It refreshes the
list and tries once more when a plan is newer than the saved list. After adding or updating a
plan it raises `currentSync.workoutsVersion`, because the user can be on another screen by then.
Only the "Find plans" screen refreshes the list, so an update badge appears after opening it.

`PlanDrawing.svelte` shows the drawing of a plan's own exercise. When it is missing, for example
because the plan came from another phone, showing it downloads the missing drawings. `ExerciseDrawing`
uses the files only as a CSS mask, or as an `img` for a WebP. The credit of such a drawing shows on
the exercise detail screen.

Starting a plan begins a new round. The round that was trained in or started last, on any
phone, is the active plan. Finished workouts and sets belong to a round, so an earlier round
never counts.

Every workout has a weekday and a letter, and the same letter is the same workout. `Plan::fill`
gives them to plans from before these existed. A round starts on a Monday (`starts_on`) and
follows the calendar. `active_on` in `workouts.rs` picks what to do:

1. a workout with a set from the last 12 hours, so training past midnight goes on
2. the workout of today
3. the earliest one left in this week, which is one that was missed or one that is coming
4. the first one of the next week

A workout that is not done before its week is over is gone. The training days the user picks when
starting (`weekdays`) belong to the round and replace those of the plan. They only fit a plan with
that many workouts in every week. Saving the plan writes them into the plan and clears them.

`day` in the tables is the place of a workout in its week and not the weekday. So moving a
workout to another weekday keeps what was done.

The plan builder edits a draft (`src/lib/plans/draft.ts`) and saves the whole plan. It
writes a repeating schedule out as separate weeks, and keeps the fields it does not show,
such as notes and the plan's own exercises. The format needs a summary, level and licence
that the builder does not ask for, so a new plan gets fixed values.

## Active workout

`Session` in `src/lib/session.svelte.ts` holds the workout on screen. A set only shows as
done after SQLite has it, and the exercise to resume at follows from the saved sets.

A logged set keeps the exercise that was done and `item`, its index in the day's exercises,
from 0. So the same exercise can come twice in one day, and a swap keeps its place.
`workout_change` holds the skip and the swap per index for that one workout; the plan does
not change. A swapped exercise takes the sets, reps and rest of the plan but not its weight.
It counts reps or seconds like the last time it was logged, otherwise `isTimed` in
`src/lib/plans/draft.ts` decides.

The screen stays on through the Screen Wake Lock API, which the Android web view supports.
