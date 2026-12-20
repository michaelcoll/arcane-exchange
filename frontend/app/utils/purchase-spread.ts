export type PurchaseSpreadKind = 'gain' | 'loss' | 'par';

/** Text colors of a spread by kind, for the card cell and the card detail. */
export const PURCHASE_SPREAD_TEXT_CLASS: Record<PurchaseSpreadKind, string> = {
  gain: 'text-emerald-600 dark:text-emerald-400',
  loss: 'text-red-500 dark:text-red-400',
  par: 'text-slate-400 dark:text-slate-500',
};

/**
 * Spread between the purchase price and the trend price, in cents. Under 3 % in either direction,
 * the spread is considered neutral (`par`). `null` without a purchase price or without a trend price.
 */
export const computePurchaseSpread = (
  purchasedCents?: number | null,
  trendCents?: number | null,
) => {
  if (!purchasedCents || purchasedCents <= 0 || trendCents == null) return null;
  const deltaCents = trendCents - purchasedCents;
  const pct = Math.round((deltaCents / purchasedCents) * 100);
  const kind: PurchaseSpreadKind = pct >= 3 ? 'gain' : pct <= -3 ? 'loss' : 'par';
  return { pct, kind, abs: Math.abs(pct), sign: pct <= 0 ? '−' : '+', deltaCents };
};
