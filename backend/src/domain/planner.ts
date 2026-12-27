import { computeReserve, type ReserveMath } from './band.js';
import { bandToBins, type BinRange } from './bins.js';

export interface ReserveSnapshot {
  inventoryUnits: bigint;
  claimsUnits: bigint;
  liabilityUnits: bigint;
  supply: bigint;
  tokensPerItem: bigint;
  quoteAssets: bigint;
  itemPriceUsd: bigint;
  stockPriceUsd: bigint;
  pricesTs: bigint;
  redeemFeeBps: bigint;
  issuePremiumBps: bigint;
  maxRatioMoveBps: bigint;
  ratioMin: bigint;
  ratioMax: bigint;
  feesQuoteAccrued: bigint;
  feesQuoteRouted: bigint;
  binStep: number;
  positionBins: BinRange | null;
}

export interface PlanInput {
  snapshot: ReserveSnapshot;
  nowSeconds: bigint;
  maxPriceAgeSeconds: bigint;
  minFeeRouteQuote: bigint;
  rebalanceToleranceBps: bigint;
}

export interface Plan {
  math: ReserveMath;
  staleOracle: boolean;
  shouldRefresh: boolean;
  feesToRoute: bigint;
  nextRatio: bigint | null;
  targetBins: BinRange;
  rebalanceNeeded: boolean;
  warnings: string[];
}

export function plan(input: PlanInput): Plan {
  const { snapshot, nowSeconds } = input;
  const math = computeReserve({
    inventoryUnits: snapshot.inventoryUnits,
    claimsUnits: snapshot.claimsUnits,
    supply: snapshot.supply,
    tokensPerItem: snapshot.tokensPerItem,
    quoteAssets: snapshot.quoteAssets,
    itemPriceUsd: snapshot.itemPriceUsd,
    stockPriceUsd: snapshot.stockPriceUsd,
    redeemFeeBps: snapshot.redeemFeeBps,
    issuePremiumBps: snapshot.issuePremiumBps,
  });

  const staleOracle = snapshot.pricesTs === 0n || nowSeconds - snapshot.pricesTs > input.maxPriceAgeSeconds;
  const warnings: string[] = [];
  if (staleOracle) warnings.push('oracle stale: redemption and issuance must be halted');

  let nextRatio: bigint | null = null;
  if (math.targetRatio > snapshot.ratioMax) {
    warnings.push('solvency bound above ratio_max: raise limits or halt redemption');
  } else if (math.freeUnits > 0n && snapshot.supply > 0n) {
    const desired = math.targetRatio > snapshot.ratioMin ? math.targetRatio : snapshot.ratioMin;
    const bounded = desired < snapshot.ratioMax ? desired : snapshot.ratioMax;
    const step = (snapshot.tokensPerItem * snapshot.maxRatioMoveBps) / 10_000n;
    const increased = snapshot.tokensPerItem + (step > 0n ? step : 1n);
    const decreased = snapshot.tokensPerItem - (step > 0n ? step : 1n);
    const moved =
      bounded > snapshot.tokensPerItem
        ? increased < bounded
          ? increased
          : bounded
        : decreased > bounded
          ? decreased
          : bounded;
    const safe = moved > math.targetRatio ? moved : math.targetRatio;
    if (safe !== snapshot.tokensPerItem) nextRatio = safe > 1n ? safe : 1n;
    const drift = Number((math.itemBackingQ12 * 10_000n) / (math.navQ12 === 0n ? 1n : math.navQ12));
    if (drift < 9_000) warnings.push('quote assets exceed 10% of NAV: procurement is lagging');
  }

  const itemPrice = Number(math.itemPriceQuote) / 1e6;
  const floorPrice = Number(math.floorQ12) / 1e12;
  const capPrice = Number(math.capQ12) / 1e12;
  const targetBins =
    itemPrice > 0 && floorPrice > 0 && capPrice > 0
      ? bandToBins(Math.max(floorPrice, 1e-12), Math.max(capPrice, floorPrice * 1.0001), snapshot.binStep)
      : { minBinId: -443, maxBinId: 443, activeId: 0 };

  let rebalanceNeeded = snapshot.positionBins === null;
  if (snapshot.positionBins) {
    const drift = Math.abs(snapshot.positionBins.activeId - targetBins.activeId);
    const width = Math.max(1, snapshot.positionBins.maxBinId - snapshot.positionBins.minBinId);
    rebalanceNeeded = (drift * 10_000) / width > Number(input.rebalanceToleranceBps);
  }

  const shouldRefresh = !staleOracle;
  const feesToRoute = snapshot.feesQuoteAccrued >= input.minFeeRouteQuote ? snapshot.feesQuoteAccrued : 0n;

  return { math, staleOracle, shouldRefresh, feesToRoute, nextRatio, targetBins, rebalanceNeeded, warnings };
}
