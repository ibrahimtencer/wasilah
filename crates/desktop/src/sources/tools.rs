use std::time::Duration;

use chrono::{Local, TimeZone, Utc};
use wasilah_core::matching::match_name;
use wasilah_core::calc;
use wasilah_core::query::{self, Moment};

use super::{Query, plain, rank};
use crate::item::{Item, Target};
use crate::process::output;
use crate::world::World;

fn worded(query: &Query) -> bool {
    query::forced(query.text).is_some_and(|text| text.contains(char::is_alphabetic))
}

pub fn is_arithmetic(query: &Query, world: &World) -> bool {
    //words after an equals sign go to qalc where it can take them, since bc reads unknown names as zero
    query::arithmetic(query.text).is_some() && !(worded(query) && world.enabled("units"))
}

pub fn is_conversion(query: &Query, world: &World) -> bool {
    //words after an equals sign, or a mix of digits and letters that no other calculating source takes
    let has = |test: fn(char) -> bool| query.text.chars().any(test);
    worded(query) || query::forced(query.text).is_none() && has(|c| c.is_ascii_digit()) && has(char::is_alphabetic) && !is_arithmetic(query, world) && !query::dice(query.text) && query::location(query.text, "").is_none()
}

fn tidy(number: &str) -> String {
    //drops trailing zeros and gives a bare decimal point its zero
    let trimmed = if number.contains('.') { number.trim_end_matches('0').trim_end_matches('.') } else { number };
    match trimmed.strip_prefix('-') {
        Some(rest) if rest.starts_with('.') => format!("-0{rest}"),
        _ if trimmed.starts_with('.') => format!("0{trimmed}"),
        _ if trimmed.is_empty() || trimmed == "-" => "0".to_string(),
        _ => trimmed.to_string(),
    }
}

fn with_bc(expression: &str) -> Option<String> {
    let scale = if expression.contains('%') { 0 } else { 10 };
    //pi and e are worked out at bc's default scale and cut to ten decimals, so they neither lose digits nor add more than other answers have
    let printed = output("bc", &["-l"], &format!("pi=4*a(1)\ne=e(1)\nscale=10\npi=pi/1\ne=e/1\nscale={scale}\n{}\n", expression.replace(',', ".")), &[("BC_LINE_LENGTH", "0")], Duration::from_secs(1))?;
    printed.lines().last().filter(|line| !line.is_empty()).map(|line| tidy(line.trim()))
}

pub fn calculator(query: &Query, _: &World) -> Vec<Item> {
    //bc does the arithmetic where it is installed, as it is on Linux and macOS, and the built-in evaluator elsewhere
    let answer = query::arithmetic(query.text).and_then(|expression| {
        let answer = if crate::system::executable_exists("bc") { with_bc(&expression) } else { calc::evaluate(&expression).map(calc::format) };
        answer.map(|answer| (expression, answer))
    });
    answer.into_iter().map(|(expression, answer)| plain("calculator", "calculator".to_string(), answer.clone(), &format!("{} = {answer}", expression.trim()), "accessories-calculator", 2500, Target::Text(answer))).collect()
}

pub fn units(query: &Query, _: &World) -> Vec<Item> {
    let text = query::forced(query.text).unwrap_or(query.text).trim();
    let answer = output("qalc", &["-t", text], "", &[], Duration::from_secs(2)).map(|printed| printed.trim().to_string()).filter(|answer| !answer.is_empty() && answer != text && !answer.contains("error") && !answer.contains("warning") && !answer.contains('\n'));
    answer.into_iter().map(|answer| plain("units", "units".to_string(), answer.clone(), &format!("{text} = {answer}"), "accessories-calculator", 650, Target::Text(answer))).collect()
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

    #[test]
    fn tidying_numbers() {
        assert_eq!(tidy("2.5000000000"), "2.5");
        assert_eq!(tidy("4.0000000000"), "4");
        assert_eq!(tidy(".5000000000"), "0.5");
        assert_eq!(tidy("-.2500000000"), "-0.25");
        assert_eq!(tidy("100"), "100");
        assert_eq!(tidy("0"), "0");
        assert_eq!(tidy(".0000000000"), "0");
    }
}
