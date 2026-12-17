use std::collections::VecDeque;

#[derive(Debug, Default)]
pub struct EventInspectorFeed {
    lines: VecDeque<String>,
}

impl EventInspectorFeed {
    pub fn push(&mut self, line: impl Into<String>) {
        if self.lines.len() >= 40 {
            self.lines.pop_front();
        }
        self.lines.push_back(line.into());
    }

    #[must_use]
    pub fn recent(&self) -> Vec<String> {
        self.lines.iter().cloned().collect()
    }
}
