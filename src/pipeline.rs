use serde::Serialize;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Stage {
    AutoLogin,
    Authenticate,
    TokenCache,
    StaticIp,
    InstrumentDownload,
    InstrumentParse,
    SpotMasterList,
    SpotPrices,
    AtmBand,
    OptionSubscribe,
    TradingEngine,
}

pub(crate) const ORDER: [Stage; 11] = [
    Stage::AutoLogin,
    Stage::Authenticate,
    Stage::TokenCache,
    Stage::StaticIp,
    Stage::InstrumentDownload,
    Stage::InstrumentParse,
    Stage::SpotMasterList,
    Stage::SpotPrices,
    Stage::AtmBand,
    Stage::OptionSubscribe,
    Stage::TradingEngine,
];

impl Stage {
    pub(crate) const fn label(self) -> &'static str {
        match self {
            Self::AutoLogin => "auto login",
            Self::Authenticate => "authenticate",
            Self::TokenCache => "token cache",
            Self::StaticIp => "static IP whitelist",
            Self::InstrumentDownload => "instrument download",
            Self::InstrumentParse => "instrument parse",
            Self::SpotMasterList => "spot master list",
            Self::SpotPrices => "spot prices",
            Self::AtmBand => "ATM band",
            Self::OptionSubscribe => "option subscribe",
            Self::TradingEngine => "trading engine",
        }
    }

    pub(crate) const fn reserved_reason(self) -> Option<&'static str> {
        match self {
            Self::TradingEngine => Some("the strategy is not built"),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Status {
    Idle,
    Running,
    Done,
    Failed,
    Blocked,
    Reset,
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct StageView {
    pub(crate) id: Stage,
    pub(crate) label: &'static str,
    pub(crate) status: Status,
    pub(crate) started_at_ms: Option<i64>,
    pub(crate) finished_at_ms: Option<i64>,
    pub(crate) duration_ms: Option<i64>,
    pub(crate) attempts: u32,
    pub(crate) detail: String,
}

impl StageView {
    fn new(id: Stage) -> Self {
        let (status, detail) = match id.reserved_reason() {
            Some(reason) => (Status::Blocked, reason.to_owned()),
            None => (Status::Idle, String::new()),
        };
        Self {
            id,
            label: id.label(),
            status,
            started_at_ms: None,
            finished_at_ms: None,
            duration_ms: None,
            attempts: 0,
            detail,
        }
    }
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct Pipeline {
    pub(crate) stages: Vec<StageView>,
}

impl Pipeline {
    pub(crate) fn new() -> Self {
        Self {
            stages: ORDER.iter().copied().map(StageView::new).collect(),
        }
    }

    fn entry(&mut self, stage: Stage) -> &mut StageView {
        let index = ORDER
            .iter()
            .position(|candidate| *candidate == stage)
            .expect("every Stage is listed in ORDER");
        &mut self.stages[index]
    }

    pub(crate) fn begin(&mut self, stage: Stage, now_ms: i64) {
        let entry = self.entry(stage);
        entry.status = Status::Running;
        entry.started_at_ms = Some(now_ms);
        entry.finished_at_ms = None;
        entry.duration_ms = None;
        entry.attempts += 1;
        entry.detail = String::new();
    }

    pub(crate) fn progress(&mut self, stage: Stage, detail: String) {
        self.entry(stage).detail = detail;
    }

    pub(crate) fn finish(&mut self, stage: Stage, detail: String, now_ms: i64) {
        let entry = self.entry(stage);
        if entry.started_at_ms.is_none() {
            entry.started_at_ms = Some(now_ms);
            entry.attempts += 1;
        }
        entry.status = Status::Done;
        entry.finished_at_ms = Some(now_ms);
        entry.duration_ms = entry.started_at_ms.map(|started| now_ms - started);
        entry.detail = detail;
    }

    pub(crate) fn fail(&mut self, stage: Stage, detail: String, now_ms: i64) {
        let entry = self.entry(stage);
        entry.status = Status::Failed;
        entry.finished_at_ms = Some(now_ms);
        entry.duration_ms = entry.started_at_ms.map(|started| now_ms - started);
        entry.detail = detail;
    }

    pub(crate) fn block(&mut self, stage: Stage, detail: String) {
        let entry = self.entry(stage);
        entry.status = Status::Blocked;
        entry.detail = detail;
    }

    pub(crate) fn hold(&mut self, stage: Stage, detail: String) {
        let entry = self.entry(stage);
        entry.status = Status::Idle;
        entry.detail = detail;
    }

    pub(crate) fn reset(&mut self) {
        for entry in &mut self.stages {
            if let Some(reason) = entry.id.reserved_reason() {
                entry.status = Status::Blocked;
                entry.detail = reason.to_owned();
            } else {
                entry.status = Status::Reset;
                entry.detail = String::new();
            }
            entry.started_at_ms = None;
            entry.finished_at_ms = None;
            entry.duration_ms = None;
            entry.attempts = 0;
        }
    }

    pub(crate) fn status_of(&self, stage: Stage) -> Status {
        ORDER
            .iter()
            .position(|candidate| *candidate == stage)
            .map_or(Status::Idle, |index| self.stages[index].status)
    }

    pub(crate) fn detail_of(&self, stage: Stage) -> &str {
        ORDER
            .iter()
            .position(|candidate| *candidate == stage)
            .map_or("", |index| self.stages[index].detail.as_str())
    }
}

#[cfg(test)]
#[path = "../tests/pipeline/stages.rs"]
mod tests;
