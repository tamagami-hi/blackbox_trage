use std::time::Instant;

use super::super::records::{BoxPhase, Mode, intent_id};
use super::super::retry::Ending;
use super::super::throttle::OrderMeter;
use super::super::venue::Placer;
use crate::market::clock::elapsed_us;
use crate::metrics::latency::LegStage;

#[derive(Debug)]
pub(crate) struct Session {
    pub(crate) day: String,
    pub(crate) placer: Placer,
    pub(crate) sequence: u64,
    pub(crate) timings: Vec<(LegStage, u64)>,
    pub(crate) backend: Vec<u64>,
    pub(crate) established: Vec<u64>,
    pub(crate) orders: OrderMeter,
    pub(crate) order_seconds: Vec<i64>,
    pub(crate) endings: Vec<(String, BoxPhase, usize, Ending)>,
}

impl Session {
    pub(crate) const fn mode(&self) -> Mode {
        self.placer.mode()
    }

    pub(crate) fn next_intent(&mut self) -> String {
        self.sequence += 1;
        intent_id(&self.day, self.sequence)
    }

    pub(crate) fn note(&mut self, stage: LegStage, since: Instant) {
        self.timings.push((stage, elapsed_us(since)));
    }

    pub(crate) fn drain_timings(&mut self) -> Vec<(LegStage, u64)> {
        std::mem::take(&mut self.timings)
    }

    pub(crate) fn note_backend(&mut self, since: Instant) {
        self.backend.push(elapsed_us(since));
    }

    pub(crate) fn drain_backend(&mut self) -> Vec<u64> {
        std::mem::take(&mut self.backend)
    }

    pub(crate) fn note_established(&mut self, tick_at: Instant) {
        self.established.push(elapsed_us(tick_at));
    }

    pub(crate) fn drain_established(&mut self) -> Vec<u64> {
        std::mem::take(&mut self.established)
    }

    pub(crate) fn ended(&mut self, intent: &str, phase: BoxPhase, leg: usize, ending: Ending) {
        self.endings.push((intent.to_owned(), phase, leg, ending));
    }

    pub(crate) fn drain_endings(&mut self) -> Vec<(String, BoxPhase, usize, Ending)> {
        std::mem::take(&mut self.endings)
    }

    pub(crate) fn drain_order_seconds(&mut self) -> Vec<i64> {
        std::mem::take(&mut self.order_seconds)
    }
}
