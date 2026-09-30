import { Facts, Group } from "../../components/Panel";
import { formatInstant, formatInteger } from "../../components/Value";
import type { AtQuoteView, DisagreementView } from "../../types/api";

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
          [
            "touch agreed, at send or at answer",
            `${formatInteger(quote.touch_agreed)} (${quote.touch_agreed_percent ?? "0.0"}%)`,
          ],
          ["all five levels agreed", formatInteger(quote.five_agreed)],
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
          ["last disagreement", disagreement(quote.last_disagreement)],
        ]}
      />
    </Group>
  );
}
