import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { describe, expect, it } from 'vitest';
import { RESERVE_SIZE, TICKET_SIZE, decodeReserve } from '../src/domain/accounts.js';
import {
  NO_DATA_INSTRUCTIONS,
  addLiquidity,
  claimFees,
  fulfilTicket,
  initReserve,
  issue,
  redeem,
  removeLiquidity,
  routeFees,
  setRoles,
  setStatus,
  updateParams,
  type InstructionSpec,
} from '../src/domain/instructions.js';
import type { ReserveParams } from '../src/domain/accounts.js';

const fixturePath = fileURLToPath(new URL('../../fixtures/reserve-account.hex', import.meta.url));
const fixture = new Uint8Array(Buffer.from(readFileSync(fixturePath, 'utf8').trim(), 'hex'));

const params: ReserveParams = {
  redeemFeeBps: 300,
  issuePremiumBps: 500,
  maxRatioMoveBps: 1_000,
  skuFeeBps: 5_000,
  brandFeeBps: 3_000,
  opsFeeBps: 2_000,
  maxPriceDeviationBps: 3_000,
  ratioMin: 1n,
  ratioMax: 1_000_000_000_000_000n,
  mintCapQuote: 0n,
  redeemCapUnits: 0n,
  epochSecs: 86_400n,
  maxPriceAgeSecs: 900n,
  redemptionSlaSecs: 2_592_000n,
};

describe('reserve account layout', () => {
  it('has the same size as the program', () => {
    expect(fixture.length).toBe(RESERVE_SIZE);
    expect(RESERVE_SIZE).toBe(595);
    expect(TICKET_SIZE).toBe(156);
  });

  it('decodes every field the program fixture asserts', () => {
    const reserve = decodeReserve(fixture);
    expect(reserve.bump).toBe(254);
    expect(reserve.status).toBe(1);
    expect(reserve.quoteDecimals).toBe(6);
    expect(reserve.baseDecimals).toBe(6);
    expect(reserve.authority).toBe('01'.repeat(32));
    expect(reserve.fulfillment).toBe('02'.repeat(32));
    expect(reserve.attestor).toBe('03'.repeat(32));
    expect(reserve.quoteMint).toBe('04'.repeat(32));
    expect(reserve.baseMint).toBe('05'.repeat(32));
    expect(reserve.brandVault).toBe('06'.repeat(32));
    expect(reserve.lbPair).toBe('07'.repeat(32));
    expect(reserve.position).toBe('08'.repeat(32));
    expect(reserve.quoteVault).toBe('09'.repeat(32));
    expect(reserve.baseVault).toBe('0a'.repeat(32));
    expect(reserve.skuHash).toBe('0b'.repeat(32));
    expect(reserve.itemPriceUsd).toBe(545_000_000n);
    expect(reserve.stockPriceUsd).toBe(78_150_000n);
    expect(reserve.pricesTs).toBe(1_700_000_000n);
    expect(reserve.pricesSeq).toBe(7);
    expect(reserve.inventoryUnits).toBe(2_000_000_000n);
    expect(reserve.supply).toBe(1_000_000_000_000n);
    expect(reserve.tokensPerItem).toBe(500_000_000n);
    expect(reserve.epoch).toBe(3);
    expect(reserve.epochStartTs).toBe(1_699_999_000n);
    expect(reserve.feesQuoteAccrued).toBe(5_000_000n);
    expect(reserve.navQuoteQ12).toBe(13_947_536_000n);
    expect(reserve.params.redeemFeeBps).toBe(300);
    expect(reserve.params.issuePremiumBps).toBe(500);
    expect(reserve.params.skuFeeBps).toBe(5_000);
    expect(reserve.params.brandFeeBps).toBe(3_000);
    expect(reserve.params.opsFeeBps).toBe(2_000);
    expect(reserve.params.epochSecs).toBe(86_400n);
  });

  it('rejects a truncated account', () => {
    expect(() => decodeReserve(fixture.subarray(0, 100))).toThrow();
  });
});

describe('instruction encoders', () => {
  const tagOf = (spec: InstructionSpec): number => Number.parseInt(spec.dataHex.slice(0, 2), 16);

  it('frames init_reserve with the documented layout', () => {
    const spec = initReserve({
      quoteDecimals: 6,
      baseDecimals: 6,
      skuHash: new Uint8Array(32).fill(9),
      tokensPerItem: 500_000_000n,
      params,
    });
    expect(tagOf(spec)).toBe(0);
    expect(spec.dataHex.length / 2).toBe(1 + 2 + 32 + 8 + 70);
    expect(spec.accounts).toEqual(['payer', 'reserve', 'quoteMint', 'baseMint', 'brandVault']);
  });

  it('encodes scalar arguments little endian', () => {
    expect(issue({ quoteIn: 1_000_000n }).dataHex).toBe('06' + '40420f0000000000');
    expect(redeem({ units: 2_000_000n }).dataHex).toBe('07' + '80841e0000000000');
    expect(routeFees({ amount: 255n }).dataHex).toBe('0b' + 'ff00000000000000');
    expect(setStatus({ status: 2 }).dataHex).toBe('0d02');
  });

  it('encodes the params block at 70 bytes', () => {
    expect(updateParams({ params }).dataHex.length / 2).toBe(1 + 70);
    expect(updateParams({ params }).dataHex.slice(2, 18)).toBe('2c01' + 'f401' + 'e803' + '8813');
  });

  it('encodes roles and tickets', () => {
    const role = setRoles({ role: 'attestor', key: new Uint8Array(32).fill(3) });
    expect(tagOf(role)).toBe(15);
    expect(role.dataHex.length / 2).toBe(34);
    expect(role.dataHex.slice(2, 4)).toBe('03');
    const ticket = fulfilTicket({ carrierHash: new Uint8Array(32).fill(0xaa) });
    expect(tagOf(ticket)).toBe(9);
    expect(ticket.dataHex.length / 2).toBe(33);
  });

  it('encodes DLMM passthrough arguments', () => {
    const claim = claimFees({ minBinId: -10, maxBinId: 10 });
    expect(tagOf(claim)).toBe(10);
    expect(claim.dataHex).toBe('0a' + 'f6ffffff' + '0a000000' + '00');
    expect(claim.accounts).toHaveLength(16);

    const claimWithHooks = claimFees({ minBinId: 0, maxBinId: 69, slices: [[1, 2]] });
    expect(tagOf(claimWithHooks)).toBe(10);
    expect(claimWithHooks.dataHex).toBe('0a' + '00000000' + '45000000' + '01' + '0102');
    expect(() => claimFees({ minBinId: 5, maxBinId: 4 })).toThrow();

    const add = addLiquidity({
      amountX: 1n,
      amountY: 2n,
      activeId: 0,
      maxActiveBinSlippage: 3,
      minBinId: -4,
      maxBinId: 4,
      strategyType: 3,
      parameters: new Uint8Array(64),
      slices: [[2, 4]],
    });
    expect(tagOf(add)).toBe(16);
    expect(add.dataHex.length / 2).toBe(1 + 8 + 8 + 4 + 4 + 4 + 4 + 1 + 64 + 1 + 2);

    const remove = removeLiquidity({
      bins: [
        { binId: -3, bps: 5_000 },
        { binId: 3, bps: 2_500 },
      ],
      slices: [],
    });
    expect(tagOf(remove)).toBe(17);
    expect(remove.dataHex.length / 2).toBe(1 + 4 + 12 + 1);
  });

  it('keeps the no-data instructions free of arguments', () => {
    expect(NO_DATA_INSTRUCTIONS.refreshNav().dataHex).toBe('0c');
    expect(NO_DATA_INSTRUCTIONS.setPool().accounts).toHaveLength(9);
  });
});
