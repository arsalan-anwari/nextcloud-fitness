use std::{fmt::Display, ops::RangeInclusive};

use serde::{Deserialize, Serialize};

use crate::measurements::Result;

#[derive(Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Plan {
    pub schema: u32,
    #[serde(default)]
    pub id: String,
    pub version: u32,
    pub title: String,
    pub summary: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    pub level: Level,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub goal: Option<Goal>,
    pub weeks: u32,
    pub days_per_week: u32,
    pub license: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub author: Option<String>,
    pub schedule: Vec<Week>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub exercises: Vec<Exercise>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub assets: Vec<Asset>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Level {
    Beginner,
    Intermediate,
    Advanced,
}

#[derive(Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Goal {
    General,
    Strength,
    Gain,
    Cut,
    Endurance,
    Mobility,
}

#[derive(Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Week {
    pub days: Vec<Day>,
}

#[derive(Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Day {
    pub name: String,
    /// The same letter is the same workout
    #[serde(skip_serializing_if = "Option::is_none")]
    pub letter: Option<char>,
    /// 1 is Monday
    #[serde(skip_serializing_if = "Option::is_none")]
    pub weekday: Option<u32>,
    pub items: Vec<Item>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Item {
    pub exercise: String,
    pub sets: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reps: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reps_max: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub seconds: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub seconds_max: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub per_side: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub weight_kg: Option<f64>,
    pub rest_seconds: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

#[derive(Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Exercise {
    pub id: String,
    pub name: String,
    pub primary_muscle: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub secondary_muscles: Vec<String>,
    pub equipment: String,
    pub steps: Vec<String>,
    pub frames: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub youtube_id: Option<String>,
    pub attribution: String,
}

#[derive(Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Asset {
    pub path: String,
    pub sha256: String,
    pub size: u32,
}

/// The training days of a week with this many workouts, when a plan does not say
const SPREAD: [&[u32]; 7] = [
    &[1],
    &[1, 4],
    &[1, 3, 5],
    &[1, 2, 4, 5],
    &[1, 2, 3, 4, 5],
    &[1, 2, 3, 4, 5, 6],
    &[1, 2, 3, 4, 5, 6, 7],
];

impl Plan {
    pub fn check(&self) -> Result<()> {
        check_range("schema", self.schema, 1..=1)?;
        check_slug(&self.id)?;
        check_range("version", self.version, 1..=u32::MAX)?;
        check_length("title", &self.title, 1..=60)?;
        check_length("summary", &self.summary, 1..=200)?;
        check_range("weeks", self.weeks, 1..=52)?;
        check_range("days_per_week", self.days_per_week, 1..=7)?;
        check_range("schedule size", self.schedule.len(), 1..=usize::MAX)?;
        for week in &self.schedule {
            check_range("days in a week", week.days.len(), 1..=7)?;
            for day in &week.days {
                check_length("day name", &day.name, 1..=40)?;
                check_range("exercises in a day", day.items.len(), 1..=usize::MAX)?;
                day.items.iter().try_for_each(Item::check)?;
            }
            week.check_days()?;
        }
        self.exercises.iter().try_for_each(Exercise::check)?;
        self.assets.iter().try_for_each(Asset::check)
    }

    /// Gives every workout a letter and a weekday when the plan does not have them
    pub fn fill(&mut self) {
        for week in &mut self.schedule {
            if week.days.iter().any(|day| day.weekday.is_none()) {
                let spread = SPREAD[week.days.len().clamp(1, 7) - 1];
                for (day, weekday) in week.days.iter_mut().zip(spread) {
                    day.weekday = Some(*weekday);
                }
            }
        }
        let mut days = self.schedule.iter().flat_map(|week| &week.days);
        if days.all(|day| day.letter.is_some()) {
            return;
        }
        let letters = self.letters();
        let days = self.schedule.iter_mut().flat_map(|week| &mut week.days);
        for (day, letter) in days.zip(letters) {
            day.letter = Some(letter);
        }
    }

    /// One letter for every name, but never for two different workouts in the same week
    fn letters(&self) -> Vec<char> {
        let mut known: Vec<(usize, &Day)> = Vec::new();
        let mut found = Vec::new();
        for (week, Week { days }) in self.schedule.iter().enumerate() {
            for day in days {
                let same = |(seen, other): &(usize, &Day)| {
                    other.name == day.name && (*seen != week || other.items == day.items)
                };
                let index = known.iter().position(same).unwrap_or(known.len());
                match known.get_mut(index) {
                    Some(entry) => *entry = (week, day),
                    None => known.push((week, day)),
                }
                found.push(index);
            }
        }
        if known.len() > 26 {
            let weeks = self.schedule.iter();
            return weeks
                .flat_map(|week| ('A'..).take(week.days.len()))
                .collect();
        }
        let letters: Vec<char> = ('A'..='Z').collect();
        found.into_iter().map(|index| letters[index]).collect()
    }

    /// Moves the workouts to these weekdays, written like "1245". Only for a plan with that many
    /// workouts in every week, because someone can change the plan after choosing the days.
    pub fn train_on(&mut self, weekdays: &str) {
        if !self
            .schedule
            .iter()
            .all(|week| week.days.len() == weekdays.len())
        {
            return;
        }
        for week in &mut self.schedule {
            let mut days: Vec<_> = week.days.iter_mut().collect();
            days.sort_by_key(|day| day.weekday);
            for (day, weekday) in days.into_iter().zip(weekdays.chars()) {
                day.weekday = weekday.to_digit(10);
            }
        }
    }

    pub fn workouts(&self) -> impl Iterator<Item = (u32, u32, &Day)> {
        (1..=self.weeks)
            .zip(self.schedule.iter().cycle())
            .flat_map(|(week, template)| {
                (1..)
                    .zip(&template.days)
                    .map(move |(day, workout)| (week, day, workout))
            })
    }
}

impl Week {
    fn check_days(&self) -> Result<()> {
        for (index, day) in self.days.iter().enumerate() {
            check_range("weekday", day.weekday, 1..=7)?;
            check_range("letter", day.letter, 'A'..='Z')?;
            for other in &self.days[..index] {
                if day.weekday.is_some() && other.weekday == day.weekday {
                    return Err("two workouts on one weekday".into());
                }
                let same = other.name == day.name && other.items == day.items;
                if day.letter.is_some() && other.letter == day.letter && !same {
                    return Err("two workouts with one letter in a week".into());
                }
            }
        }
        Ok(())
    }
}

impl Item {
    fn check(&self) -> Result<()> {
        check_slug(&self.exercise)?;
        check_range("sets", self.sets, 1..=20)?;
        check_reps_or_seconds(self.reps, self.seconds)?;
        check_range("reps", self.reps, 1..=100)?;
        check_range("seconds", self.seconds, 1..=7200)?;
        check_range(
            "reps_max",
            self.reps_max,
            self.reps.unwrap_or(100) + 1..=100,
        )?;
        check_range(
            "seconds_max",
            self.seconds_max,
            self.seconds.unwrap_or(7200) + 1..=7200,
        )?;
        check_range("weight_kg", self.weight_kg, 0.0..=1000.0)?;
        check_range("rest_seconds", self.rest_seconds, 0..=900)?;
        check_length("note", self.note.as_deref().unwrap_or_default(), 0..=200)
    }
}

impl Exercise {
    fn check(&self) -> Result<()> {
        check_slug(&self.id)?;
        check_length("exercise name", &self.name, 1..=60)?;
        check_range("steps", self.steps.len(), 1..=usize::MAX)?;
        check_range("frames", self.frames.len(), 1..=6)?;
        self.frames.iter().try_for_each(|path| check_path(path))?;
        let is_video_id = |id: &String| {
            id.len() == 11
                && id
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
        };
        if !self.youtube_id.as_ref().is_none_or(is_video_id) {
            return Err("invalid youtube_id".into());
        }
        Ok(())
    }
}

impl Asset {
    fn check(&self) -> Result<()> {
        check_path(&self.path)?;
        check_range("asset size", self.size, 1..=5_242_880)?;
        let is_hex = |b| matches!(b, b'0'..=b'9' | b'a'..=b'f');
        if self.sha256.len() != 64 || !self.sha256.bytes().all(is_hex) {
            return Err("invalid sha256".into());
        }
        Ok(())
    }
}

pub fn check_range<T: PartialOrd + Display>(
    name: &str,
    value: impl Into<Option<T>>,
    range: RangeInclusive<T>,
) -> Result<()> {
    if value.into().is_some_and(|value| !range.contains(&value)) {
        let (min, max) = range.into_inner();
        return Err(format!("{name} must be between {min} and {max}").into());
    }
    Ok(())
}

/// See Plan::train_on
pub fn check_weekdays(weekdays: &str) -> Result<()> {
    let days = weekdays.as_bytes();
    let valid = !days.is_empty()
        && days.iter().all(|day| (b'1'..=b'7').contains(day))
        && days.is_sorted_by(|a, b| a < b);
    if !valid {
        return Err(format!("invalid weekdays {weekdays:?}").into());
    }
    Ok(())
}

pub fn check_reps_or_seconds(reps: Option<u32>, seconds: Option<u32>) -> Result<()> {
    if reps.is_some() == seconds.is_some() {
        return Err("give either reps or seconds".into());
    }
    Ok(())
}

pub fn check_slug(id: &str) -> Result<()> {
    let is_word = |word: &str| {
        !word.is_empty()
            && word
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
    };
    if id.len() > 64 || !id.split('-').all(is_word) {
        return Err(format!("invalid id {id:?}").into());
    }
    Ok(())
}

pub fn check_length(name: &str, text: &str, range: RangeInclusive<usize>) -> Result<()> {
    check_range(&format!("{name} length"), text.chars().count(), range)
}

fn check_path(path: &str) -> Result<()> {
    let name = path
        .strip_prefix("assets/")
        .and_then(|name| name.strip_suffix(".svg").or(name.strip_suffix(".webp")));
    let is_name = |name: &str| {
        !name.is_empty()
            && name
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
    };
    if !name.is_some_and(is_name) {
        return Err(format!("invalid asset path {path:?}").into());
    }
    Ok(())
}

#[cfg(test)]
pub mod tests {
    use serde_json::{Value, json};

    use super::*;

    pub fn sample() -> Value {
        json!({
            "schema": 1, "id": "sample", "version": 1, "title": "Sample", "summary": "For tests",
            "description": "Rest between days", "level": "beginner", "goal": "general",
            "weeks": 3, "days_per_week": 2, "license": "CC0-1.0", "author": "Me",
            "schedule": [
                { "days": [
                    { "name": "A", "letter": "A", "weekday": 1, "items": [
                        { "exercise": "squat", "sets": 3, "reps": 8, "reps_max": 12,
                          "weight_kg": 40.5, "rest_seconds": 90, "note": "Slow" },
                        { "exercise": "plank", "sets": 2, "seconds": 30, "seconds_max": 45,
                          "per_side": true, "rest_seconds": 60 }
                    ] },
                    { "name": "B", "letter": "B", "weekday": 4, "items": [
                        { "exercise": "my-row", "sets": 3, "reps": 10, "rest_seconds": 90 }
                    ] }
                ] },
                { "days": [
                    { "name": "C", "letter": "C", "weekday": 1, "items": [
                        { "exercise": "squat", "sets": 5, "reps": 5, "rest_seconds": 180 }
                    ] }
                ] }
            ],
            "exercises": [{
                "id": "my-row", "name": "My row", "primary_muscle": "Back",
                "secondary_muscles": ["Biceps"], "equipment": "Cable", "steps": ["Pull"],
                "frames": ["assets/my-row-1.svg"], "youtube_id": "VmqDIL2x_-k",
                "attribution": "Me"
            }],
            "assets": [{ "path": "assets/my-row-1.svg", "sha256": "0a".repeat(32), "size": 100 }]
        })
    }

    fn parse(plan: Value) -> Result<Plan> {
        let plan: Plan = serde_json::from_value(plan)?;
        plan.check()?;
        Ok(plan)
    }

    #[test]
    fn keeps_every_field_of_a_valid_plan() {
        let plan = parse(sample()).unwrap();
        assert_eq!(serde_json::to_value(plan).unwrap(), sample());
    }

    /// The letter and weekday of every workout, per week
    fn days(plan: &Plan) -> Vec<String> {
        let show = |day: &Day| format!("{}{}", day.letter.unwrap(), day.weekday.unwrap());
        let weeks = plan.schedule.iter();
        weeks
            .map(|week| week.days.iter().map(show).collect::<Vec<_>>().join(" "))
            .collect()
    }

    /// A plan from before letters and weekdays, with a workout per name
    fn older(weeks: &[&[&str]]) -> Plan {
        let day = |name: &&str| {
            let exercise = name.to_lowercase();
            let items = json!([{ "exercise": exercise, "sets": 3, "reps": 8, "rest_seconds": 90 }]);
            json!({ "name": name, "items": items })
        };
        let mut plan = sample();
        plan["schedule"] = weeks
            .iter()
            .map(|names| json!({ "days": names.iter().map(day).collect::<Vec<_>>() }))
            .collect();
        parse(plan).unwrap()
    }

    #[test]
    fn an_older_plan_gets_letters_and_weekdays() {
        let mut plan = older(&[&["Push", "Pull", "Push"], &["Pull", "Push"], &["Legs"]]);
        plan.fill();
        assert_eq!(days(&plan), ["A1 B3 A5", "B1 A4", "C1"]);
        plan.check().unwrap();

        let mut plan = older(&[&["Push", "Push"]]);
        plan.schedule[0].days[1].items[0].sets = 4;
        plan.fill();
        assert_eq!(days(&plan), ["A1 B4"], "two workouts with one name");
        plan.check().unwrap();

        let names: Vec<_> = (0..28).map(|number| format!("Day{number}")).collect();
        let names: Vec<_> = names.iter().map(String::as_str).collect();
        let mut plan = older(&names.chunks(7).collect::<Vec<_>>());
        plan.fill();
        assert_eq!(days(&plan)[3], "A1 B2 C3 D4 E5 F6 G7", "more than 26 names");

        let mut plan = parse(sample()).unwrap();
        plan.fill();
        assert_eq!(serde_json::to_value(plan).unwrap(), sample());
    }

    #[test]
    fn workouts_move_to_the_chosen_weekdays() {
        let mut plan = older(&[&["Push", "Pull", "Push"], &["Pull", "Push", "Pull"]]);
        plan.fill();
        plan.schedule[0].days.swap(0, 2);
        plan.train_on("257");
        assert_eq!(days(&plan), ["A7 B5 A2", "B2 A5 B7"]);
        plan.train_on("25");
        assert_eq!(
            days(&plan),
            ["A7 B5 A2", "B2 A5 B7"],
            "another number of days"
        );

        for bad in ["", "0", "8", "21", "11", "1,2", "12345678"] {
            assert!(check_weekdays(bad).is_err(), "{bad}");
        }
        check_weekdays("1234567").unwrap();
    }

    #[test]
    fn rejects_bad_plans() {
        let item = |fields: Value| {
            let mut item = json!({ "exercise": "squat", "sets": 3, "rest_seconds": 90 });
            item.as_object_mut()
                .unwrap()
                .extend(fields.as_object().unwrap().clone());
            item
        };
        let first = "/schedule/0/days/0/items/0";
        for (pointer, value) in [
            ("/schema", json!(2)),
            ("/id", json!("../sample")),
            ("/id", json!("a--b")),
            ("/id", json!("a".repeat(65))),
            ("/version", json!(0)),
            ("/title", json!("")),
            ("/title", json!("a".repeat(61))),
            ("/summary", json!("a".repeat(201))),
            ("/level", json!("expert")),
            ("/goal", json!("fun")),
            ("/weeks", json!(0)),
            ("/weeks", json!(53)),
            ("/weeks", json!("3")),
            ("/days_per_week", json!(8)),
            ("/schedule", json!([])),
            ("/schedule/0/days", json!([])),
            ("/schedule/0/days/0/name", json!("")),
            ("/schedule/0/days/0/items", json!([])),
            ("/schedule/0/days/0/weekday", json!(0)),
            ("/schedule/0/days/0/weekday", json!(8)),
            ("/schedule/0/days/0/weekday", json!(4)),
            ("/schedule/0/days/0/letter", json!("a")),
            ("/schedule/0/days/0/letter", json!("AB")),
            ("/schedule/0/days/0/letter", json!("B")),
            (first, item(json!({}))),
            (first, item(json!({ "reps": 8, "seconds": 30 }))),
            (first, item(json!({ "reps": 0 }))),
            (first, item(json!({ "reps": 101 }))),
            (first, item(json!({ "reps": 8, "reps_max": 8 }))),
            (first, item(json!({ "reps": 8, "reps_max": 101 }))),
            (first, item(json!({ "reps": 8, "seconds_max": 40 }))),
            (first, item(json!({ "seconds": 30, "reps_max": 12 }))),
            (first, item(json!({ "seconds": 7201 }))),
            (first, item(json!({ "reps": 8, "sets": 21 }))),
            (first, item(json!({ "reps": 8, "weight_kg": -1 }))),
            (first, item(json!({ "reps": 8, "rest_seconds": 901 }))),
            (first, item(json!({ "reps": 8, "note": "a".repeat(201) }))),
            (first, item(json!({ "reps": 8, "tempo": 3 }))),
            (first, item(json!({ "reps": 8, "exercise": "Squat" }))),
            ("/exercises/0/id", json!("My row")),
            ("/exercises/0/steps", json!([])),
            ("/exercises/0/frames/0", json!("assets/../row.svg")),
            ("/exercises/0/youtube_id", json!("a?autoplay=")),
            ("/assets/0/path", json!("assets/row.html")),
            ("/assets/0/path", json!("/assets/row.svg")),
            ("/assets/0/sha256", json!("0A".repeat(32))),
            ("/assets/0/size", json!(5_242_881)),
        ] {
            let mut plan = sample();
            *plan.pointer_mut(pointer).unwrap() = value.clone();
            assert!(parse(plan).is_err(), "{pointer} {value}");
        }
    }
}
