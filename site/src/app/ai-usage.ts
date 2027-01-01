// The shape of GET /api/app/ai-usage and how its figures are worded. Costs are estimates at public API list prices,
// and a model without a price has no cost: it is never shown as $0.

export interface Tokens { input: number; output: number; cache_read: number; cache_write: number; total: number }
export interface Spend {
  tokens: Tokens;
  /** null: tokens exist and none has a price. */
  cost_usd: number | null;
  unpriced_tokens: number;
  self_reported: boolean;
}
export interface Timed extends Spend { counted_s: number; cost_per_counted_hour_usd: number | null }
export interface AiUsage {
  from: string;
  to: string;
  today: string;
  timezone: string;
  collecting: boolean;
  has_data: boolean;
  estimate: string;
  plan_month_cents: number | null;
  totals: Timed;
  days: (Timed & { date: string })[];
  models: (Spend & { model: string })[];
  tools: (Spend & { id: string; name: string })[];
  projects: (Timed & { project: string })[];
}

export const NO_PRICE = "No price";

export function money(usd: number | null): string {
  if (usd === null) return NO_PRICE;
  if (usd > 0 && usd < 0.01) return "under $0.01";
  return usd.toLocaleString("en-US", { style: "currency", currency: "USD" });
}

/** "950", "12.4K", "3.1M". */
export const compact = (n: number) => n.toLocaleString("en-US", { notation: "compact", maximumFractionDigits: 1 });

/** A cost that leaves some tokens out says so. */
export const costText = (row: Spend) => (row.cost_usd !== null && row.unpriced_tokens > 0 ? `${money(row.cost_usd)} + no price` : money(row.cost_usd));

/** The typed monthly price in whole cents. "" forgets it; undefined: not a price the server takes. */
export function planCents(text: string): number | null | undefined {
  if (!text.trim()) return null;
  const cents = Math.round(Number(text) * 100);
  return Number.isFinite(cents) && cents >= 0 && cents <= 10_000_000 ? cents : undefined;
}
