import { describe, expect, it } from 'vitest';
import { encodePayload, decodePayload, type AttestationInput } from '../src/domain/attestation.js';
import { computeReserve, redemptionTokens } from '../src/domain/band.js';
import { bandToBins, binPrice, priceToBinId } from '../src/domain/bins.js';
import { plan, type ReserveSnapshot } from '../src/domain/planner.js';
import { twap } from '../src/services/oracle.js';

const ITEM_SCALE = 1_000_000n;

const fixture: AttestationInput = {
  reserve: new Uint8Array(32).fill(7),
  kind: 'both',
  itemPriceUsd: 545_000_000n,
  stockPriceUsd: 78_150_000n,
  inventoryDeltaUnits: 3n,
  clearsLiabilityUnits: 2n,
  quoteDelta: 1n,
  epoch: 9,
  ts: 1_700_000_000n,
  nonce: 5n,
};

describe('attestation payload', () => {
  it('matches the on-chain byte layout', () => {
    const encoded = encodePayload(fixture);
    expect(encoded.length).toBe(108);
    expect(Buffer.from(encoded).toString('hex')).toBe(
        '48415443485f4154544553545f5631' +
        '0707070707070707070707070707070707070707070707070707070707070707' +
        '03' +
        '400a7c20000000007079a80400000000030000000000000002000000000000000100000000000000' +
        '09000000' +
        '00f1536500000000' +
        '0500000000000000',
    );
  });

  it('round trips', () => {
    expect(decodePayload(encodePayload(fixture))).toEqual(fixture);
  });

  it('rejects a bad domain', () => {
    const bytes = encodePayload(fixture);
    bytes[0] = 0;
    expect(() => decodePayload(bytes)).toThrow();
  });
});

describe('reserve math', () => {
  const base = {
    inventoryUnits: 2_000n * ITEM_SCALE,
    claimsUnits: 0n,
    supply: 1_000_000_000_000n,
    tokensPerItem: 500_000_000n,
    quoteAssets: 0n,
    itemPriceUsd: 545_000_000n,
    stockPriceUsd: 78_150_000n,
    redeemFeeBps: 300n,
    issuePremiumBps: 500n,
  };

  it('matches the Rust reference numbers', () => {
    const math = computeReserve(base);
    expect(math.itemPriceQuote).toBe(6_973_768n);
    expect(math.navQ12).toBe(13_947_536_000n);
    expect(math.floorQ12).toBe(13_541_297_087n);
    expect(math.capQ12).toBe(14_644_912_800n);
    expect(math.targetRatio).toBe(500_000_000n);
  });

  it('prices redemption at the floor after fees', () => {
    expect(redemptionTokens(10n * ITEM_SCALE, 500_000_000n, 300n)).toBe(5_150_000_000n);
  });

  it('counts quote assets in NAV', () => {
    const withCash = computeReserve({ ...base, quoteAssets: 50_000_000_000n });
    expect(withCash.navQ12).toBeGreaterThan(computeReserve(base).navQ12);
  });

  it('derives the ratio from free inventory after claims', () => {
    const claimed = computeReserve({ ...base, claimsUnits: 100n * ITEM_SCALE, supply: 950_000_000_000n });
    expect(claimed.freeUnits).toBe(1_900n * ITEM_SCALE);
    expect(claimed.targetRatio).toBe(500_000_000n);
  });
});

describe('bin math', () => {
  it('inverts price to bin id', () => {
    for (const binId of [-500, -1, 0, 1, 17, 500]) {
      const price = binPrice(binId, 20);
      expect(priceToBinId(price, 20)).toBe(binId);
    }
  });

  it('is monotonic', () => {
    expect(binPrice(10, 25)).toBeGreaterThan(binPrice(9, 25));
  });

  it('builds a band around the floor and cap', () => {
    const range = bandToBins(0.0135, 0.0147, 20);
    expect(range.minBinId).toBeLessThan(range.maxBinId);
    const active = binPrice(range.activeId, 20);
    expect(active).toBeGreaterThan(0.0135);
    expect(active).toBeLessThan(0.0147);
  });

  it('rejects ranges wider than a position allows', () => {
    expect(() => bandToBins(0.0001, 1, 100)).toThrow();
  });
});

describe('oracle twap', () => {
  const now = new Date('2026-09-25T12:00:00Z');
  const print = (price: bigint, daysAgo: number, venue = 'eBay sold') => ({
    venue,
    soldPriceUsd: price,
    soldAt: new Date(now.getTime() - daysAgo * 86_400_000),
  });

  it('averages fresh sold prints', () => {
    const result = twap([print(500n, 1), print(520n, 2), print(540n, 3)], now);
    expect(result.priceUsd).toBe(520n);
    expect(result.samples).toBe(3);
  });

  it('ignores stale prints outside the window', () => {
    const result = twap([print(500n, 1), print(900n, 40)], now);
    expect(result.samples).toBe(1);
    expect(result.priceUsd).toBe(500n);
  });

  it('trims outliers on both ends', () => {
    const prints = [print(10n, 1), print(500n, 2), print(510n, 3), print(520n, 4), print(9_999n, 5)];
    const result = twap(prints, now, { windowDays: 14, maxPrints: 60, trimBps: 2_000 });
    expect(result.priceUsd).toBe(510n);
  });

  it('returns zero when nothing is fresh', () => {
    expect(twap([print(500n, 60)], now).priceUsd).toBe(0n);
  });
});

describe('planner', () => {
  const now = 1_800_000_000n;
  const snapshot: ReserveSnapshot = {
    inventoryUnits: 2_250n * ITEM_SCALE,
    claimsUnits: 0n,
    liabilityUnits: 0n,
    supply: 1_000_000_000_000n,
    tokensPerItem: 500_000_000n,
    quoteAssets: 0n,
    itemPriceUsd: 545_000_000n,
    stockPriceUsd: 78_150_000n,
    pricesTs: now - 60n,
    redeemFeeBps: 300n,
    issuePremiumBps: 500n,
    maxRatioMoveBps: 1_000n,
    ratioMin: 1n,
    ratioMax: 1_000_000_000_000_000n,
    feesQuoteAccrued: 5_000_000n,
    feesQuoteRouted: 0n,
    binStep: 20,
    positionBins: null,
  };

  it('tightens the ratio when fee-funded inventory grows', () => {
    const result = plan({
      snapshot,
      nowSeconds: now,
      maxPriceAgeSeconds: 900n,
      minFeeRouteQuote: 1_000_000n,
      rebalanceToleranceBps: 2_500n,
    });
    expect(result.nextRatio).not.toBeNull();
    expect(result.nextRatio!).toBeLessThan(snapshot.tokensPerItem);
    expect(result.nextRatio!).toBeGreaterThanOrEqual(result.math.targetRatio);
    expect(result.feesToRoute).toBe(5_000_000n);
    expect(result.rebalanceNeeded).toBe(true);
  });

  it('halts when the oracle is stale', () => {
    const result = plan({
      snapshot: { ...snapshot, pricesTs: now - 10_000n },
      nowSeconds: now,
      maxPriceAgeSeconds: 900n,
      minFeeRouteQuote: 1_000_000n,
      rebalanceToleranceBps: 2_500n,
    });
    expect(result.staleOracle).toBe(true);
    expect(result.shouldRefresh).toBe(false);
    expect(result.warnings.length).toBeGreaterThan(0);
  });

  it('does not rebalance inside tolerance', () => {
    const first = plan({
      snapshot,
      nowSeconds: now,
      maxPriceAgeSeconds: 900n,
      minFeeRouteQuote: 1_000_000n,
      rebalanceToleranceBps: 2_500n,
    });
    const second = plan({
      snapshot: { ...snapshot, positionBins: first.targetBins },
      nowSeconds: now,
      maxPriceAgeSeconds: 900n,
      minFeeRouteQuote: 1_000_000n,
      rebalanceToleranceBps: 2_500n,
    });
    expect(second.rebalanceNeeded).toBe(false);
  });
});
