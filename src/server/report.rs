use crate::box_arbitrage::universe::{Catalog, band};
use crate::dhan::instruments::{MAX_CONNECTIONS, MAX_PER_CONNECTION};

pub(crate) fn report_catalog(catalog: &Catalog) {
    let report = &catalog.report;

    println!(
        "Front-expiry universe as of {}: {} indices, {} F&O stocks, nothing expiring before {} \
         ({} trading days out)",
        report.as_of,
        report.index_underlyings,
        report.stock_underlyings,
        report.earliest_expiry,
        report.min_days_to_expiry
    );

    println!(
        "  spot by REST   {:>6} instruments                  ({} index, {} equity; none on \
         the feed)",
        catalog.spot.len(),
        report.spot_index,
        report.spot_equity
    );
    println!(
        "  ATM +-{} band   {:>6} legs plan    {:>3} ladders    (awaiting a first spot print)",
        band::STRIKES_PER_SIDE,
        report.band_legs,
        report.band_chains
    );

    let connections = catalog.planned_connections();
    println!(
        "  planned total  {:>6} instruments  {:>3} messages   {} of {} connections",
        catalog.planned_total(),
        catalog.planned_messages(),
        connections,
        MAX_CONNECTIONS
    );

    if connections == 1 {
        println!(
            "                 {} slots spare in the single connection",
            MAX_PER_CONNECTION - catalog.planned_total()
        );
    } else {
        println!(
            "                 over one connection by {} instruments",
            catalog.planned_total() - MAX_PER_CONNECTION
        );
    }

    if report.inconsistent_ladders > 0 {
        println!(
            "  {} chain(s) dropped for disagreeing on lot size or tick size across the expiry",
            report.inconsistent_ladders
        );
    }

    if !report.unresolved.is_empty() {
        println!(
            "  {} underlying(s) dropped for having no spot instrument:",
            report.unresolved.len()
        );
        for key in &report.unresolved {
            println!("        {:<9} {}", key.segment.as_str(), key.symbol);
        }
    }
}
