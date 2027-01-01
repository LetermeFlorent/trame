use std::ffi::OsString;
use std::path::Path;

use super::tab::{
    TabChange, shown_color, shown_fill, shown_icon, shown_name, shown_question, typed_rerun,
};
use super::tell;
use crate::host::persist;
use crate::host::update::{INSTALL_FLAG, UPDATED_FLAG};
use crate::session::pty;

pub const WORD: &str = "tab";

const OPTIONS: [&str; 6] = ["--name", "--color", "--fill", "--icon", "--ask", "--rerun"];

const USAGE: &str = "\
usage: trame tab [--name <text>] [--color <color>] [--fill on|off] [--icon <icon>] [--ask <question>]
                 [--rerun <command>]

Changes the Trame tab this command runs in.

  --name <text>    name shown on the tab, 60 characters at most, \"\" for the automatic one
  --color <color>  red, orange, yellow, green, teal, blue, purple, pink, #rrggbb, or none
  --fill on|off    colours the whole terminal background with the tab colour, or not
  --icon <icon>    grid, terminal, folder, code, server, globe, database, gear, an emoji,
                   one or two letters, or none
  --ask <question> marks the tab as waiting for an answer, until Enter is typed in it, or \"\"
  --rerun <command>
                   command typed in the tab when Trame opens it again, one line of 1000
                   characters at most, \"\" for none";

pub fn unknown_word(mut args: impl Iterator<Item = OsString>) -> Option<OsString> {
    args.find(|arg| arg != INSTALL_FLAG && arg != UPDATED_FLAG && !Path::new(arg).exists())
}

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
    let mut change = TabChange::default();
    let mut words = words.iter();
    while let Some(word) = words.next() {
        let (option, joined) = match word.split_once('=') {
            Some((option, value)) => (option, Some(value)),
            None => (word.as_str(), None),
        };
        if !OPTIONS.contains(&option) {
            return Err(format!("{word} is not known\n\n{USAGE}"));
        }
        let value = joined
            .or_else(|| words.next().map(String::as_str))
            .ok_or_else(|| format!("{option} needs a value\n\n{USAGE}"))?;
        let wrong = |kind: &str| format!("{value} is not {kind}\n\n{USAGE}");
        match option {
            "--name" => change.name = Some(shown_name(value)),
            "--ask" => change.ask = Some(shown_question(value)),
            "--fill" => {
                change.fill = Some(shown_fill(value).ok_or_else(|| wrong("on or off"))?);
            }
            "--rerun" => {
                let line = typed_rerun(value).ok_or_else(|| wrong("a command of one line"))?;
                change.rerun = Some(line);
            }
            "--icon" => change.icon = Some(shown_icon(value).ok_or_else(|| wrong("an icon"))?),
            _ => change.color = Some(shown_color(value).ok_or_else(|| wrong("a color"))?),
        }
    }
    if !change.asks() {
        return Err(format!("nothing to change\n\n{USAGE}"));
    }
    change.tab = tab.ok_or("this command does not run in a Trame tab")?;
    Ok(change)
}
