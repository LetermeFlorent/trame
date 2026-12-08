use std::time::Instant;

use super::Document;
use super::cursor::{next_boundary, previous_boundary};

impl Document {
    pub fn insert(&mut self, text: &str) -> bool {
        if !self.takes_input() || text.is_empty() {
            return false;
        }
        let text = text.replace("\r\n", "\n").replace('\r', "\n");
        let rest = self.lines[self.line].split_off(self.column);
        let mut parts = text.split('\n');
        if let Some(head) = parts.next() {
            self.lines[self.line].push_str(head);
        }
        for part in parts {
            self.line += 1;
            self.lines.insert(self.line, part.to_owned());
        }
        self.column = self.lines[self.line].len();
        self.lines[self.line].push_str(&rest);
        self.touch()
    }

    pub fn erase_back(&mut self) -> bool {
        if !self.takes_input() || (self.line == 0 && self.column == 0) {
            return false;
        }
        match self.column {
            0 => {
                let joined = self.lines.remove(self.line);
                self.line -= 1;
                self.column = self.lines[self.line].len();
                self.lines[self.line].push_str(&joined);
            }
            _ => {
                let start = previous_boundary(&self.lines[self.line], self.column);
                self.lines[self.line].replace_range(start..self.column, "");
                self.column = start;
            }
        }
        self.touch()
    }

    pub fn erase_forward(&mut self) -> bool {
        if !self.takes_input() {
            return false;
        }
        let current = &self.lines[self.line];
        if self.column < current.len() {
            let end = next_boundary(current, self.column);
            self.lines[self.line].replace_range(self.column..end, "");
            return self.touch();
        }
        if self.line + 1 >= self.lines.len() {
            return false;
        }
        let joined = self.lines.remove(self.line + 1);
        self.lines[self.line].push_str(&joined);
        self.touch()
    }

    fn touch(&mut self) -> bool {
        self.changed = Some(Instant::now());
        true
    }
}
