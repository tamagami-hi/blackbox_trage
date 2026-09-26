use serde::Serialize;

use crate::strategy::fees::{RateCard, Tariffs};
use crate::strategy::money::{Money, format_rupees};

#[derive(Clone, Debug, Serialize)]
pub(crate) struct ProfilesView {
    pub(crate) names: Vec<String>,
    pub(crate) active_name: Option<String>,
    pub(crate) last_used: Option<String>,
    pub(crate) active_revision: Option<u64>,
    pub(crate) saved_revision: Option<u64>,
    pub(crate) applied_at_ms: Option<i64>,
    pub(crate) tariffs: Option<TariffsView>,
    pub(crate) active_profile: Option<crate::control::profiles::Profile>,
    pub(crate) published_card: TariffsView,
}

impl Default for ProfilesView {
    fn default() -> Self {
        Self {
            names: Vec::new(),
            active_name: None,
            last_used: None,
            active_revision: None,
            saved_revision: None,
            applied_at_ms: None,
            tariffs: None,
            active_profile: None,
            published_card: TariffsView::of(&crate::strategy::fees::PUBLISHED_TARIFFS),
        }
    }
}

impl ProfilesView {
    pub(crate) fn of(profiles: &crate::control::revisions::Profiles) -> Self {
        Self {
            names: profiles.names(),
            active_name: profiles.active_name.clone(),
            last_used: profiles.last_used(),
            active_revision: profiles.active.map(|active| active.revision),
            saved_revision: profiles
                .active_name
                .as_ref()
                .and_then(|name| profiles.saved_revision(name)),
            applied_at_ms: profiles.active.map(|active| active.applied_at_ms),
            tariffs: profiles
                .active_profile()
                .map(|profile| TariffsView::of(&profile.tariffs)),
            active_profile: profiles.active_profile(),
            published_card: TariffsView::of(&crate::strategy::fees::PUBLISHED_TARIFFS),
        }
    }
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct TariffRowView {
    pub(crate) key: &'static str,
    pub(crate) label: &'static str,
    pub(crate) micro_percent: i64,
    pub(crate) percent: String,
    pub(crate) basis: &'static str,
    pub(crate) source: &'static str,
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct TariffsView {
    pub(crate) version: String,
    pub(crate) brokerage_per_order: String,
    pub(crate) brokerage_per_order_paise: i64,
    pub(crate) rows: Vec<TariffRowView>,
    pub(crate) contract_note_verified: bool,
}

impl TariffsView {
    pub(crate) fn of(tariffs: &Tariffs) -> Self {
        Self {
            version: RateCard::of(tariffs).version.label(),
            brokerage_per_order: format_rupees(Money::from_paise(
                tariffs.brokerage_per_order_paise,
            )),
            brokerage_per_order_paise: tariffs.brokerage_per_order_paise,
            rows: vec![
                row(
                    "sell_securities_transaction_tax",
                    "securities transaction tax",
                    tariffs.sell_securities_transaction_tax,
                    "premium turnover, sell legs only",
                    "NSE / Finance Act 2026, effective 2026-04-01",
                ),
                row(
                    "exchange_transaction",
                    "exchange transaction charge",
                    tariffs.exchange_transaction,
                    "premium turnover, both sides",
                    "NSE",
                ),
                row(
                    "investor_protection_fund",
                    "investor protection fund",
                    tariffs.investor_protection_fund,
                    "premium turnover, both sides",
                    "NSE",
                ),
                row(
                    "securities_board",
                    "SEBI turnover fee",
                    tariffs.securities_board,
                    "premium turnover, both sides",
                    "SEBI",
                ),
                row(
                    "buy_stamp_duty",
                    "stamp duty",
                    tariffs.buy_stamp_duty,
                    "premium turnover, buy legs only",
                    "state stamp duty, buy side",
                ),
                row(
                    "goods_and_services_tax",
                    "GST",
                    tariffs.goods_and_services_tax,
                    "brokerage + exchange + SEBI, not on STT or stamp duty",
                    "GST Council",
                ),
            ],
            contract_note_verified: false,
        }
    }
}

fn row(
    key: &'static str,
    label: &'static str,
    micro_percent: i64,
    basis: &'static str,
    source: &'static str,
) -> TariffRowView {
    TariffRowView {
        key,
        label,
        micro_percent,
        percent: format_micro_percent(micro_percent),
        basis,
        source,
    }
}

pub(crate) fn format_micro_percent(micro_percent: i64) -> String {
    let whole = micro_percent / 1_000_000;
    let fraction = (micro_percent % 1_000_000).unsigned_abs();
    if fraction == 0 {
        return format!("{whole}");
    }
    let mut digits = format!("{fraction:06}");
    while digits.ends_with('0') {
        digits.pop();
    }
    format!("{whole}.{digits}")
}
