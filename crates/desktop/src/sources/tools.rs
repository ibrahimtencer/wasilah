use std::time::Duration;

use chrono::{Local, TimeZone, Utc};
use wasilah_core::matching::match_name;
use wasilah_core::query::{self, Moment};

use super::{Query, plain, rank};
use crate::item::{Item, Target};
use crate::process::output;
use crate::world::World;

pub fn is_calculation(query: &Query, _: &World) -> bool {
    //arithmetic, anything after an equals sign, or a mix of digits and letters that no other source takes, such as 10 km to mi
    let has = |test: fn(char) -> bool| query.text.chars().any(test);
    query::arithmetic(query.text).is_some() || has(|c| c.is_ascii_digit()) && has(char::is_alphabetic) && !query::dice(query.text) && query::location(query.text, "").is_none()
}

pub fn calculator(query: &Query, _: &World) -> Vec<Item> {
    //qalc answers arithmetic, functions, constants, and unit conversions, with exact integers, at most ten decimals, and one unit rather than a mix such as 1 h + 30 min; in plain arithmetic a comma is a decimal point, and qalc's Unicode minus becomes a hyphen
    let arithmetic = query::arithmetic(query.text);
    let typed = arithmetic.clone().unwrap_or_else(|| query.text.to_string());
    let expression = if typed.contains(char::is_alphabetic) { query::temperature(&typed).unwrap_or_else(|| typed.trim().to_string()) } else { typed.trim().replace(',', ".") };
    let unspaced = |text: &str| text.split_whitespace().collect::<String>();
    let answer = output("qalc", &["-t", "-s", "precision 30", "-s", "max decimals 10", "-s", "autoconversion none", &expression], "", &[], Duration::from_secs(2))
        .map(|printed| printed.trim().replace('\u{2212}', "-"))
        .filter(|answer| !answer.is_empty() && (query::forced(query.text).is_some() || unspaced(answer) != unspaced(&expression)) && !answer.contains("error") && !answer.contains("warning") && !answer.contains('\n'));
    let rank = if arithmetic.is_some() { 2500 } else { 650 };
    answer.into_iter().map(|answer| plain("calculator", "calculator".to_string(), answer.clone(), &format!("{expression} = {answer}"), "accessories-calculator", rank, Target::Text(answer))).collect()
}

pub fn dice(query: &Query, _: &World) -> Vec<Item> {
    let text = query.text.trim();
    let rolled = output("rolldice", &text.split_whitespace().collect::<Vec<_>>(), "", &[], Duration::from_secs(1)).map(|printed| printed.split_whitespace().collect::<Vec<_>>().join(" ")).filter(|rolled| !rolled.is_empty());
    rolled.into_iter().map(|rolled| plain("dice", "dice".to_string(), rolled.clone(), &format!("Rolled {text}"), "applications-games", 2400, Target::Text(rolled))).collect()
}

pub fn date_time(query: &Query, _: &World) -> Vec<Item> {
    let now = Local.timestamp_opt(query.now, 0).single().unwrap_or_else(Local::now);
    let current = query::moments(query.text).into_iter().enumerate().map(|(place, moment)| {
        let (text, detail) = match moment {
            Moment::Date => (now.format("%Y-%m-%d").to_string(), "Today's date"),
            Moment::Time => (now.format("%H:%M:%S").to_string(), "The current time"),
            Moment::DateTime => (now.format("%Y-%m-%d %H:%M:%S").to_string(), "The current date and time"),
            Moment::Utc => (now.with_timezone(&Utc).format("%Y-%m-%d %H:%M:%S UTC").to_string(), "The current time in UTC"),
            Moment::Unix => (query.now.to_string(), "The current Unix time"),
        };
        plain("date-time", format!("date-time:{moment:?}"), text.clone(), detail, "x-office-calendar", 900 - place as u32, Target::Text(text))
    });
    let decoded = query::timestamp(query.text).and_then(|seconds| Local.timestamp_opt(seconds, 0).single()).map(|moment| {
        let text = moment.format("%Y-%m-%d %H:%M:%S").to_string();
        plain("date-time", "date-time:decoded".to_string(), text.clone(), &format!("Unix time {} in your time zone", query.text.trim()), "x-office-calendar", 2400, Target::Text(text))
    });
    current.chain(decoded).collect()
}

pub fn system(query: &Query, world: &World) -> Vec<Item> {
    //each action answers to its title and to a few other words
    let known = [
        ("lock", "Lock screen", "", "Locks the screen", "system-lock-screen"),
        ("logout", "Log out", "sign out", "Ends your session", "system-log-out"),
        ("suspend", "Suspend", "sleep", "Puts the computer to sleep", "system-suspend"),
        ("hibernate", "Hibernate", "", "Saves your session to disk and powers off", "system-hibernate"),
        ("restart", "Restart", "reboot", "Restarts the computer", "system-reboot"),
        ("shutdown", "Shut down", "power off", "Turns the computer off", "system-shutdown"),
    ];
    world
        .system
        .iter()
        .filter_map(|action| {
            let (_, title, other, detail, icon) = known.iter().find(|(id, ..)| *id == action.id)?;
            let titled = match_name(query.text, title, &query.options);
            let found = titled.clone().or_else(|| match_name(query.text, other, &query.options))?;
            let id = format!("system:{}", action.id);
            Some(Item { ranges: titled.map(|found| found.ranges).unwrap_or_default(), ..plain("system", id.clone(), title.to_string(), detail, icon, rank(&found, 20, &id, query, world), Target::System(action.command.clone())) })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn answer(text: &str) -> Option<String> {
        let query = Query { text, options: wasilah_core::matching::Options { fuzzy: false, initials: false }, now: 0 };
        calculator(&query, &World::default()).first().map(|item| item.title.clone())
    }

    #[test]
    fn qalc_answers_exactly_and_plainly() {
        if !crate::system::executable_exists("qalc") {
            return;
        }
        assert_eq!(answer("2^100").as_deref(), Some("1267650600228229401496703205376"));
        assert_eq!(answer("1/3").as_deref(), Some("0.3333333333"));
        assert_eq!(answer("-2^2").as_deref(), Some("-4"));
        assert_eq!(answer("2,5*2").as_deref(), Some("5"));
        assert_eq!(answer("=pi+3").as_deref(), Some("6.1415926536"));
        assert_eq!(answer("=42").as_deref(), Some("42"));
        assert_eq!(answer("2x"), None);
        assert_eq!(answer("1 h + 30 min").as_deref(), Some("90 min"));
        assert_eq!(answer("-3 km to m").as_deref(), Some("-3000 m"));
        assert_eq!(answer("100 C to F").as_deref(), Some("212 \u{b0}F"));
    }
}
