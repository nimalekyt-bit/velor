use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FlightEvent {
    pub timestamp_ms: u128,
    pub category: String,
    pub detail: String,
}

pub struct FlightRecorder {
    capacity: usize,
    events: Mutex<VecDeque<FlightEvent>>,
}

impl FlightRecorder {
    #[must_use]
    pub fn new(capacity: usize) -> Self {
        Self {
            capacity: capacity.max(32),
            events: Mutex::new(VecDeque::with_capacity(capacity.max(32))),
        }
    }

    pub fn record(&self, category: &str, detail: impl Into<String>) {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis())
            .unwrap_or(0);
        let cutoff = now.saturating_sub(60_000);
        if let Ok(mut guard) = self.events.lock() {
            while let Some(front) = guard.front() {
                if front.timestamp_ms < cutoff || guard.len() >= self.capacity {
                    guard.pop_front();
                } else {
                    break;
                }
            }
            guard.push_back(FlightEvent {
                timestamp_ms: now,
                category: category.to_owned(),
                detail: detail.into(),
            });
        }
    }

    #[must_use]
    pub fn snapshot(&self) -> Vec<FlightEvent> {
        self.events
            .lock()
            .map(|g| g.iter().cloned().collect())
            .unwrap_or_default()
    }
}
