use std::ffi::OsString;

use super::tab::{TabChange, shown_color, shown_fill, shown_name};
use super::tell;
use crate::host::persist;
use crate::session::pty;

pub const WORD: &str = "tab";

const USAGE: &str = "\
usage: trame tab [--name <text>] [--color <color>] [--fill on|off]

Changes the Trame tab this command runs in.

  --name <text>    name shown on the tab, 60 characters at most, \"\" for the automatic one
  --color <color>  red, orange, yellow, green, teal, blue, purple, pink, #rrggbb, or none
  --fill on|off    colours the whole terminal background with the tab colour, or not";

pub fn run(args: impl Iterator<Item = OsString>) -> i32 {
    let words: Vec<String> = args.map(|arg| arg.to_string_lossy().into_owned()).collect();
    if words.iter().any(|word| word == "--help" || word == "-h") {
        println!("{USAGE}");
        return 0;
    }
    match changed(&words) {
        Ok(()) => 0,
        Err(problem) => {
            eprintln!("trame tab: {problem}");
            1
        }
    }
}

fn changed(words: &[String]) -> Result<(), String> {
    let change = asked(words, pty::current_tab())?;
    let folder = persist::app_dir().ok_or("the Trame folder is unknown")?;
    tell(&folder, &change).map_err(|error| format!("Trame does not answer: {error}"))
}

pub fn asked(words: &[String], tab: Option<String>) -> Result<TabChange, String> {
    let mut change = TabChange {
        tab: String::new(),
        name: None,
        color: None,
        fill: None,
    };
    let mut words = words.iter();
    while let Some(word) = words.next() {
        let (option, joined) = match word.split_once('=') {
            Some((option, value)) => (option, Some(value)),
            None => (word.as_str(), None),
        };
        if !matches!(option, "--name" | "--color" | "--fill") {
            return Err(format!("{word} is not known\n\n{USAGE}"));
        }
        let value = joined
            .or_else(|| words.next().map(String::as_str))
            .ok_or_else(|| format!("{option} needs a value\n\n{USAGE}"))?;
        if option == "--name" {
            change.name = Some(shown_name(value));
        } else if option == "--fill" {
            let fill = shown_fill(value);
            change.fill = Some(fill.ok_or_else(|| format!("{value} is not on or off\n\n{USAGE}"))?);
        } else {
            let color = shown_color(value);
            change.color = Some(color.ok_or_else(|| format!("{value} is not a color\n\n{USAGE}"))?);
        }
    }
    if !change.asks() {
        return Err(format!("nothing to change\n\n{USAGE}"));
    }
    change.tab = tab.ok_or("this command does not run in a Trame tab")?;
    Ok(change)
}
