export const BINS_PER_ARRAY = 70;
export const MAX_CPI_ACCOUNTS = 20;
export const CLAIM_FEE_ACCOUNTS = 14;
export const LIQUIDITY_FIXED_ACCOUNTS = 16;
export const REMOVE_LIQUIDITY_FIXED_ACCOUNTS = 17;

export function resolvePoolSides(input: { tokenX: string; tokenY: string; quoteMint: string; baseMint: string }): {
  quoteIsX: boolean;
} {
  if (input.tokenX === input.quoteMint && input.tokenY === input.baseMint) return { quoteIsX: true };
  if (input.tokenY === input.quoteMint && input.tokenX === input.baseMint) return { quoteIsX: false };
  throw new Error(
    `DLMM pair trades ${input.tokenX}/${input.tokenY}, reserve needs ${input.quoteMint}/${input.baseMint}`,
  );
}

export function binArrayIndex(binId: number): number {
  if (!Number.isInteger(binId)) throw new Error(`bin id must be an integer: ${binId}`);
  return Math.floor(binId / BINS_PER_ARRAY);
}

export interface BinArrayCoverage {
  index: number;
  lowerBinId: number;
  upperBinId: number;
}

export function binArrayCoverage(minBinId: number, maxBinId: number): BinArrayCoverage[] {
  if (!Number.isInteger(minBinId) || !Number.isInteger(maxBinId)) {
    throw new Error(`bin range must be integers: ${minBinId}..${maxBinId}`);
  }
  if (minBinId > maxBinId) throw new Error(`bin range is inverted: ${minBinId}..${maxBinId}`);
  const first = binArrayIndex(minBinId);
  const last = binArrayIndex(maxBinId);
  const out: BinArrayCoverage[] = [];
  for (let index = first; index <= last; index += 1) {
    out.push({
      index,
      lowerBinId: index * BINS_PER_ARRAY,
      upperBinId: index * BINS_PER_ARRAY + BINS_PER_ARRAY - 1,
    });
  }
  return out;
}

export function assertCpiBudget(input: { fixed: number; remaining: number; label: string }): void {
  const total = input.fixed + input.remaining;
  if (total > MAX_CPI_ACCOUNTS) {
    throw new Error(
      `${input.label} needs ${total} CPI accounts (${input.fixed} fixed + ${input.remaining} remaining), cap is ${MAX_CPI_ACCOUNTS}`,
    );
  }
}

export function clampBinRange(input: {
  activeId: number;
  span: number;
  minBinId?: number;
  maxBinId?: number;
}): { minBinId: number; maxBinId: number } {
  if (!Number.isInteger(input.activeId)) throw new Error(`active bin must be an integer: ${input.activeId}`);
  if (!Number.isInteger(input.span) || input.span < 0) throw new Error(`span must be a positive integer: ${input.span}`);
  const lower = input.activeId - input.span;
  const upper = input.activeId + input.span;
  const minBinId = input.minBinId === undefined ? lower : Math.max(lower, input.minBinId);
  const maxBinId = input.maxBinId === undefined ? upper : Math.min(upper, input.maxBinId);
  if (minBinId > maxBinId) {
    throw new Error(`clamped bin range is empty: ${minBinId}..${maxBinId}`);
  }
  return { minBinId, maxBinId };
}

export const STRATEGY_PROGRAM_TYPE = { spot: 6, curve: 7, bidask: 8 } as const;

export type StrategyName = keyof typeof STRATEGY_PROGRAM_TYPE;

export function programStrategyType(strategy: string): number {
  const value = STRATEGY_PROGRAM_TYPE[strategy as StrategyName];
  if (value === undefined) throw new Error(`unknown strategy ${strategy}, use spot|curve|bidask`);
  return value;
}

export function strategyParameters(singleSidedX: boolean): Uint8Array {
  const blob = new Uint8Array(64);
  blob[0] = singleSidedX ? 1 : 0;
  return blob;
}

export function removalSchedule(binIds: readonly number[], bps: number): { binId: number; bps: number }[] {
  if (binIds.length === 0) throw new Error('removal needs at least one bin');
  if (binIds.length > 16) throw new Error(`removal accepts at most 16 bins, got ${binIds.length}`);
  if (!Number.isInteger(bps) || bps <= 0 || bps > 10_000) throw new Error(`bps must be within 1..10000: ${bps}`);
  return binIds.map((binId) => ({ binId, bps }));
}
