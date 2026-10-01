import { formatInstant, formatInteger } from "../../components/Value";
import type { AtQuoteView, DisagreementView, GapView } from "../../types/api";
import type { Lead } from "../../types/metrics";
import { Card, whenAny } from "./EvaluationCards";

function side(price: string | null): string {
  return price ?? "empty";
}

export function disagreement(last: DisagreementView): string {
  return `${last.security_id} at ${formatInstant(last.at_ms)}: quote ${side(last.quote_bid)} / ${side(
    last.quote_ask,
  )}, 20-level ${side(last.deep_bid)} / ${side(last.deep_ask)}`;
}

export function gapText(gap: GapView): string {
  if (gap.samples === 0) {
    return "—";
  }
  return `${gap.p50 ?? "₹0.00"} · 90th ${gap.p90 ?? "₹0.00"}`;
}

export function ageText(age: Lead): string {
  if (age.samples === 0 || age.p50 === null) {
    return "—";
  }
  return `${formatInteger(age.p50)} ms · 90th ${formatInteger(age.p90 ?? age.p50)} ms`;
}

export function QuoteAgreement({ quote }: { quote: AtQuoteView | null }) {
  if (quote === null || (quote.compared === 0 && quote.not_comparable === 0)) {
    return (
      <Card title="20-level vs Dhan's quote" rows={[]}>
        <p className="muted">no quote call has covered a 20-level book yet</p>
      </Card>
    );
  }
  return (
    <Card
      title="20-level vs Dhan's quote"
      rows={[
        ["compared", formatInteger(quote.compared)],
        ["touch gap", gapText(quote.touch_gap)],
        ["net gap", gapText(quote.net_gap)],
        ["book age", ageText(quote.deep_age_ms)],
        [
          "both: pass · refuse",
          `${formatInteger(quote.both_passed)} · ${formatInteger(quote.both_refused)}`,
        ],
        [
          "one side: 20-level · quote",
          `${formatInteger(quote.deep_passed_quote_refused)} · ${formatInteger(
            quote.deep_refused_quote_passed,
          )}`,
        ],
        ...whenAny([["no four 20-level books", quote.not_comparable]]),
      ]}
    >
      {quote.last_disagreement === null ? null : (
        <p className="muted eval-note">last apart: {disagreement(quote.last_disagreement)}</p>
      )}
    </Card>
  );
}
