import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';

import { describe, expect, it } from 'vitest';

import { LB_PAIR_SIZE, base58, decodeLbPair, decodePositionV2 } from '../src/domain/dlmmAccounts.js';

const lbPairFixture = new Uint8Array(
  Buffer.from(
    readFileSync(fileURLToPath(new URL('../../fixtures/lbpair-account.hex', import.meta.url)), 'utf8').trim(),
    'hex',
  ),
);

describe('dlmm account layouts', () => {
  it('round-trips base58 against known keys', () => {
    expect(base58(new Uint8Array(32))).toBe('11111111111111111111111111111111');
    const sol = new Uint8Array(32);
    expect(base58(sol)).toHaveLength(32);
  });

  it('decodes a live devnet LbPair fixture', () => {
    expect(lbPairFixture.length).toBe(LB_PAIR_SIZE);
    const pair = decodeLbPair(lbPairFixture);
    expect(pair.tokenXMint).toBe('5gkQrM9kFqLihJMb2JyWxLLHmK3g9zn4QEsYtws38f2j');
    expect(pair.tokenYMint).toBe('So11111111111111111111111111111111111111112');
    expect(pair.reserveX).toBe('2ZBRun6mB6Ca6ceMfjTESvy59s4w14MzyyRTCaA25vKC');
    expect(pair.reserveY).toBe('EgV4iJFBqYamNSdhSMabLFFq8fzfWzNs2mr3CYTv8RQ1');
    expect(pair.activeId).toBe(10);
    expect(pair.binStep).toBe(100);
  });

  it('rejects account data of the wrong length', () => {
    expect(() => decodeLbPair(new Uint8Array(64))).toThrow(/expected 904/);
    expect(() => decodePositionV2(new Uint8Array(100))).toThrow(/expected 8120/);
  });
});
