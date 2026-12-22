use super::{Document, Spot};

impl Document {
    pub fn selection(&self) -> Option<(Spot, Spot)> {
        let anchor = self.anchor.filter(|anchor| *anchor != self.cursor)?;
        Some((anchor.min(self.cursor), anchor.max(self.cursor)))
    }

    pub fn selected_text(&self) -> Option<String> {
        self.selection()
            .map(|(start, end)| self.between(start, end))
    }

    pub fn place(&mut self, spot: Spot, extend: bool) {
        self.anchor = extend.then(|| self.anchor.unwrap_or(self.cursor));
        self.cursor = self.settled(spot);
        self.goal = None;
    }

    pub fn select_word(&mut self, spot: Spot) {
        let (start, end) = self.word_at(self.settled(spot));
        self.select(start, end);
    }

    pub fn select_line(&mut self, line: usize) {
        let line = line.min(self.lines.len() - 1);
        let end = match line + 1 < self.lines.len() {
            true => (line + 1, 0),
            false => (line, self.lines[line].len()),
        };
        self.select((line, 0), end);
    }

    pub fn select_all(&mut self) {
        if self.preview.is_none() {
            self.select((0, 0), self.end());
        }
    }

    fn select(&mut self, start: Spot, end: Spot) {
        self.anchor = Some(start);
        self.cursor = end;
        self.goal = None;
    }

    pub(super) fn between(&self, start: Spot, end: Spot) -> String {
        if start.0 == end.0 {
            return self.lines[start.0][start.1..end.1].to_owned();
        }
        let mut text = self.lines[start.0][start.1..].to_owned();
        for line in &self.lines[start.0 + 1..end.0] {
            text.push('\n');
            text.push_str(line);
        }
        text.push('\n');
        text.push_str(&self.lines[end.0][..end.1]);
        text
    }
}
