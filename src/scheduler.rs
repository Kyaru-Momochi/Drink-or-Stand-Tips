use std::time::{Duration, Instant};

use crate::config::AppConfig;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ReminderKind {
    Water,
    Stand,
}

#[derive(Clone, Debug)]
pub struct ReminderTimers {
    water_next: Instant,
    stand_next: Instant,
    water_open: bool,
    stand_open: bool,
    water_enabled: bool,
    stand_enabled: bool,
}

impl ReminderTimers {
    pub fn new(cfg: &AppConfig, now: Instant) -> Self {
        Self {
            water_next: now + minutes(cfg.water_interval_minutes),
            stand_next: now + minutes(cfg.stand_interval_minutes),
            water_open: false,
            stand_open: false,
            water_enabled: cfg.water_enabled,
            stand_enabled: cfg.stand_enabled,
        }
    }

    pub fn due(&mut self, now: Instant) -> Vec<ReminderKind> {
        let mut due = Vec::new();

        if self.water_enabled && !self.water_open && now >= self.water_next {
            self.water_open = true;
            due.push(ReminderKind::Water);
        }

        if self.stand_enabled && !self.stand_open && now >= self.stand_next {
            self.stand_open = true;
            due.push(ReminderKind::Stand);
        }

        due
    }

    pub fn close(&mut self, kind: ReminderKind, cfg: &AppConfig, closed_at: Instant) {
        match kind {
            ReminderKind::Water => {
                self.water_open = false;
                self.water_next = closed_at + minutes(cfg.water_interval_minutes);
            }
            ReminderKind::Stand => {
                self.stand_open = false;
                self.stand_next = closed_at + minutes(cfg.stand_interval_minutes);
            }
        }
    }

    pub fn reconfigure(&mut self, cfg: &AppConfig, now: Instant) {
        self.water_enabled = cfg.water_enabled;
        self.stand_enabled = cfg.stand_enabled;

        if !self.water_open {
            self.water_next = now + minutes(cfg.water_interval_minutes);
        }
        if !self.stand_open {
            self.stand_next = now + minutes(cfg.stand_interval_minutes);
        }
    }
}

fn minutes(value: u32) -> Duration {
    Duration::from_secs(value.max(1) as u64 * 60)
}
