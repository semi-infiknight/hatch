import { BPS, ITEM_SCALE, Q12, USD_SCALE, addBps, divBps, mulDiv, mulDivUp } from './units.js';

export interface ReserveMathInput {
  inventoryUnits: bigint;
  claimsUnits: bigint;
  supply: bigint;
  tokensPerItem: bigint;
  quoteAssets: bigint;
  itemPriceUsd: bigint;
  stockPriceUsd: bigint;
  redeemFeeBps: bigint;
  issuePremiumBps: bigint;
}

export interface ReserveMath {
  itemPriceQuote: bigint;
  freeUnits: bigint;
  itemBackingQ12: bigint;
  navQ12: bigint;
  floorQ12: bigint;
  capQ12: bigint;
  targetRatio: bigint;
  redemptionTokensForItem: bigint;
}

export function itemPriceQuote(itemPriceUsd: bigint, stockPriceUsd: bigint): bigint {
  if (itemPriceUsd <= 0n || stockPriceUsd <= 0n) throw new Error('bad oracle');
  return mulDiv(itemPriceUsd, USD_SCALE, stockPriceUsd);
}

export function computeReserve(input: ReserveMathInput): ReserveMath {
  const priceQuote = itemPriceQuote(input.itemPriceUsd, input.stockPriceUsd);
  const freeUnits = input.inventoryUnits > input.claimsUnits ? input.inventoryUnits - input.claimsUnits : 0n;
  const itemValue = mulDiv(freeUnits, priceQuote, ITEM_SCALE);
  const itemBackingQ12 = input.supply === 0n ? 0n : mulDiv(itemValue, Q12, input.supply);
  const navQ12 = input.supply === 0n ? 0n : mulDiv(itemValue + input.quoteAssets, Q12, input.supply);
  const floorQ12 = divBps(itemBackingQ12, input.redeemFeeBps);
  const capQ12 = addBps(navQ12, input.issuePremiumBps);
  const targetRatio =
    freeUnits === 0n || input.supply === 0n ? input.tokensPerItem : mulDivUp(input.supply, ITEM_SCALE, freeUnits);
  const redemptionTokensForItem = mulDivUp(
    input.tokensPerItem * (BPS + input.redeemFeeBps),
    ITEM_SCALE,
    BPS * ITEM_SCALE,
  );
  return {
    itemPriceQuote: priceQuote,
    freeUnits,
    itemBackingQ12,
    navQ12,
    floorQ12,
    capQ12,
    targetRatio,
    redemptionTokensForItem,
  };
}

export function redemptionTokens(units: bigint, tokensPerItem: bigint, redeemFeeBps: bigint): bigint {
  return mulDivUp(units * tokensPerItem, BPS + redeemFeeBps, ITEM_SCALE * BPS);
}

export function quotePerTokenUsd(navQ12: bigint, stockPriceUsd: bigint): number {
  return Number((navQ12 * stockPriceUsd) / (Q12 * USD_SCALE));
}
