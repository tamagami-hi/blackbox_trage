import { Facts, Group } from "../../components/Panel";
import { formatInstant, formatInteger } from "../../components/Value";
import type { AtQuoteView, DisagreementView, GapView } from "../../types/api";
import type { Lead } from "../../types/metrics";

function side(price: string | null): string {
  return price ?? "empty";
}

function disagreement(last: DisagreementView | null): string {
  if (last === null) {
    return "none yet";
  }
  return `${last.security_id} at ${formatInstant(last.at_ms)}: quote ${side(last.quote_bid)} / ${side(
    last.quote_ask,
  )}, 20-level ${side(last.deep_bid)} / ${side(last.deep_ask)}`;
}

function gapText(gap: GapView, counted: string): string {
  if (gap.samples === 0) {
    return "none yet";
  }
  return `median ${gap.p50 ?? "₹0.00"} · 90th ${gap.p90 ?? "₹0.00"} · ${formatInteger(
    gap.samples,
  )} ${counted}`;
}

function ageText(age: Lead): string {
  if (age.samples === 0 || age.p50 === null) {
    return "none yet";
  }
  return `median ${formatInteger(age.p50)} ms · 90th ${formatInteger(age.p90 ?? age.p50)} ms`;
}

export function QuoteAgreement({ quote }: { quote: AtQuoteView | null }) {
  if (quote === null || (quote.compared === 0 && quote.not_comparable === 0)) {
    return (
      <Group label="20-level book at Dhan's quote">
        <p className="muted">no quote call has covered a 20-level book yet</p>
      </Group>
    );
  }
  return (
    <Group label="20-level book at Dhan's quote">
      <Facts
        tight
        rows={[
          ["contracts compared", formatInteger(quote.compared)],
          ["20-level touch from the quote", gapText(quote.touch_gap, "sides")],
          ["20-level net less the quote's, per entry", gapText(quote.net_gap, "entries")],
          ["20-level book's age at the call", ageText(quote.deep_age_ms)],
          ["entries both passed", formatInteger(quote.both_passed)],
          ["entries both refused", formatInteger(quote.both_refused)],
          [
            "20-level passed, quote refused",
            formatInteger(quote.deep_passed_quote_refused),
          ],
          [
            "20-level refused, quote passed",
            formatInteger(quote.deep_refused_quote_passed),
          ],
          [
            "entries without four live 20-level books",
            formatInteger(quote.not_comparable),
          ],
          ["last touch apart", disagreement(quote.last_disagreement)],
        ]}
      />
    </Group>
  );
}
