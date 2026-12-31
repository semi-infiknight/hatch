import { describe, expect, it } from 'vitest';

import {
  BINS_PER_ARRAY,
  MAX_CPI_ACCOUNTS,
  assertCpiBudget,
  binArrayCoverage,
  binArrayIndex,
  clampBinRange,
  removalSchedule,
  resolvePoolSides,
} from '../src/domain/dlmmPlan.js';

describe('dlmm planning', () => {
  it('maps pool sides onto the reserve quote and base mints', () => {
    expect(resolvePoolSides({ tokenX: 'q', tokenY: 'b', quoteMint: 'q', baseMint: 'b' })).toEqual({
      quoteIsX: true,
    });
    expect(resolvePoolSides({ tokenX: 'b', tokenY: 'q', quoteMint: 'q', baseMint: 'b' })).toEqual({
      quoteIsX: false,
    });
    expect(() => resolvePoolSides({ tokenX: 'x', tokenY: 'y', quoteMint: 'q', baseMint: 'b' })).toThrow(
      /trades x\/y/,
    );
  });

  it('floors bin ids into array indexes, negatives included', () => {
    expect(BINS_PER_ARRAY).toBe(70);
    expect(binArrayIndex(0)).toBe(0);
    expect(binArrayIndex(69)).toBe(0);
    expect(binArrayIndex(70)).toBe(1);
    expect(binArrayIndex(-1)).toBe(-1);
    expect(binArrayIndex(-70)).toBe(-1);
    expect(binArrayIndex(-71)).toBe(-2);
    expect(() => binArrayIndex(1.5)).toThrow();
  });

  it('covers a bin range with the right number of arrays', () => {
    expect(binArrayCoverage(0, 0)).toEqual([{ index: 0, lowerBinId: 0, upperBinId: 69 }]);
    expect(binArrayCoverage(-1, 1)).toEqual([{ index: -1, lowerBinId: -70, upperBinId: -1 }, { index: 0, lowerBinId: 0, upperBinId: 69 }]);
    expect(binArrayCoverage(65, 75).map((entry) => entry.index)).toEqual([0, 1]);
    expect(() => binArrayCoverage(5, 4)).toThrow(/inverted/);
  });

  it('keeps a CPI inside the on-chain account table', () => {
    expect(() => assertCpiBudget({ fixed: 14, remaining: 6, label: 'claim_fees' })).not.toThrow();
    expect(() => assertCpiBudget({ fixed: 14, remaining: 7, label: 'claim_fees' })).toThrow(
      new RegExp(`cap is ${MAX_CPI_ACCOUNTS}`),
    );
  });

  it('clamps the working range around the active bin', () => {
    expect(clampBinRange({ activeId: 100, span: 3 })).toEqual({ minBinId: 97, maxBinId: 103 });
    expect(clampBinRange({ activeId: 100, span: 3, minBinId: 99, maxBinId: 101 })).toEqual({
      minBinId: 99,
      maxBinId: 101,
    });
    expect(() => clampBinRange({ activeId: 0, span: 2, minBinId: 5, maxBinId: 9 })).toThrow(/empty/);
  });

  it('builds a removal schedule the program accepts', () => {
    expect(removalSchedule([-1, 0, 1], 10_000)).toEqual([
      { binId: -1, bps: 10_000 },
      { binId: 0, bps: 10_000 },
      { binId: 1, bps: 10_000 },
    ]);
    expect(() => removalSchedule([], 10_000)).toThrow();
    expect(() => removalSchedule(Array.from({ length: 17 }, (_, index) => index), 10_000)).toThrow(/at most 16/);
    expect(() => removalSchedule([0], 0)).toThrow();
    expect(() => removalSchedule([0], 10_001)).toThrow();
  });
});
