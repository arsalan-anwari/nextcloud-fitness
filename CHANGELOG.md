# Changelog

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## Unreleased

### Added
- Project scaffold: Tauri 2, Svelte 5, Bits UI, and an APK built by GitHub Actions.
- Explore, Home and Plan tabs. The Android back button goes back before it leaves the app.
- An animated drawing for each of the 132 exercises, available offline.
- Log your weight, waist, other body sizes and body fat, for now or an earlier moment.
- Measurement history with a chart per measurement. Earlier entries can be changed or deleted.
- Home shows your active plan, the change in your weight and waist, and your weight chart.
- Explore: tap a muscle on the body, which fits on the screen without scrolling. The filter button
  opens search and filters for muscle, equipment, difficulty and type.
- A detail screen for every exercise with its animated drawing, muscles, equipment and difficulty.
- Set a goal to cut, gain or maintain. Home shows whether your weight is on track for it, and your
  weekly change.
- Plan tab: open, start, edit, copy and delete your own plans. Starting a plan or deleting one asks
  first when it would stop the round you are doing.
- Plan builder: make a plan of up to 52 weeks with your own days, sets, reps or seconds, weight and
  rest time, and copy a week. Leaving with unsaved changes asks first.
- Workouts are on days of the week. Home shows your week, whether today is a rest day or a workout
  day, and which workout it is: A, B, C and so on. One workout can be on several days.
- Choose your training days when you start a plan.
- A missed workout can still be done in the same week. After that the plan goes on with the next one.
- A short description, steps and common mistakes for all 132 exercises.
- Follow today's workout from Home: change weight and reps in place and tick off each set. Every
  set is saved at once, so you can stop at any moment and continue at the same exercise.
- Skip an exercise or swap it for another one, for this workout only.
- The screen stays on during a workout.
- Rest timer that vibrates and plays a soft sound, also with the screen off.
- Settings: turn the sound and vibration of the rest timer on or off.
- One page with all credits and licences, readable offline.
- Icons on the buttons you use most.
- Settings: connect your Nextcloud account by signing in in your browser, and sign out again.
- Your measurements, plans, workouts and goal sync with your Nextcloud when you open the app and
  after every change. Settings shows when that was last done.
- Syncing starts again as soon as the connection is back.
- The app asks before it copies your data to another account.
- A set, skip or swap from your other phone shows up in the workout you have open.
- Find plans: choose a ready-made plan by level, look through it and add it to your plans.
- Update an added plan when a newer version is out. If you changed the plan, your version is kept as a
  copy.
- Drawings for exercises that come with a plan.
- Watch a video of every exercise in the app, also full screen, or open it in YouTube. Nothing is
  loaded from YouTube before you tap.
- Large text no longer hides what you type in a number field or cuts off the tab bar.
- Better videos and texts for exercises reach the app without an update.

### Changed
- Plank, side plank and hollow body hold show one still drawing, and the mountain climber moves its leg.
- Clearer movement in the drawings of the cable lateral raise and the wrist curl.
- Much less text on every screen.
- A swapped exercise counts reps or seconds by itself.
- Home shows an empty weight chart until you log your first weight.
