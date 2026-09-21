use crate::dhan_api::instruments::{Catalog, MAX_CONNECTIONS, MAX_PER_CONNECTION};

pub(crate) fn report_catalog(catalog: &Catalog) {
    let report = &catalog.report;

    println!(
        "Front-expiry universe as of {}: {} indices, {} F&O stocks",
        report.as_of, report.index_underlyings, report.stock_underlyings
    );

    println!(
        "  spot           {:>6} instruments  {:>3} messages   ({} index, {} equity)",
        catalog.spot.len(),
        catalog.spot.message_count(),
        report.spot_index,
        report.spot_equity
    );
    println!(
        "  ATM +-5 band   {:>6} legs plan    {:>3} ladders    (awaiting a first spot print)",
        report.band_legs, report.band_chains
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
