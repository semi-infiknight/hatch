import type { ReserveParams } from './accounts.js';
import { TAG } from './units.js';

export interface InstructionSpec {
  tag: number;
  name: string;
  dataHex: string;
  accounts: readonly string[];
}

const toHex = (bytes: Uint8Array): string => Buffer.from(bytes).toString('hex');

function frame(tag: number, body: Uint8Array): string {
  const buffer = Buffer.alloc(1 + body.length);
  buffer.writeUInt8(tag, 0);
  Buffer.from(body).copy(buffer, 1);
  return buffer.toString('hex');
}

const u8 = (value: number): Buffer => {
  if (!Number.isInteger(value) || value < 0 || value > 255) throw new Error(`u8 out of range: ${value}`);
  return Buffer.from([value]);
};

const u16 = (value: number): Buffer => {
  const buffer = Buffer.alloc(2);
  buffer.writeUInt16LE(value);
  return buffer;
};

const u32 = (value: number): Buffer => {
  const buffer = Buffer.alloc(4);
  buffer.writeUInt32LE(value);
  return buffer;
};

const i32 = (value: number): Buffer => {
  const buffer = Buffer.alloc(4);
  buffer.writeInt32LE(value);
  return buffer;
};

const u64 = (value: bigint): Buffer => {
  const buffer = Buffer.alloc(8);
  buffer.writeBigUInt64LE(value);
  return buffer;
};

const i64 = (value: bigint): Buffer => {
  const buffer = Buffer.alloc(8);
  buffer.writeBigInt64LE(value);
  return buffer;
};

const bytes32 = (value: Uint8Array | string): Buffer => {
  const buffer = typeof value === 'string' ? Buffer.from(value, 'hex') : Buffer.from(value);
  if (buffer.length !== 32) throw new Error(`expected 32 bytes, got ${buffer.length}`);
  return buffer;
};

export function encodeParams(params: ReserveParams): Buffer {
  const parts = [
    u16(params.redeemFeeBps),
    u16(params.issuePremiumBps),
    u16(params.maxRatioMoveBps),
    u16(params.skuFeeBps),
    u16(params.brandFeeBps),
    u16(params.opsFeeBps),
    u16(params.maxPriceDeviationBps),
    u64(params.ratioMin),
    u64(params.ratioMax),
    u64(params.mintCapQuote),
    u64(params.redeemCapUnits),
    i64(params.epochSecs),
    i64(params.maxPriceAgeSecs),
    i64(params.redemptionSlaSecs),
  ];
  const buffer = Buffer.concat(parts);
  if (buffer.length !== 70) throw new Error(`params must be 70 bytes, got ${buffer.length}`);
  return buffer;
}

export function initReserve(input: {
  quoteDecimals: number;
  baseDecimals: number;
  skuHash: Uint8Array | string;
  tokensPerItem: bigint;
  params: ReserveParams;
}): InstructionSpec {
  const body = Buffer.concat([
    u8(input.quoteDecimals),
    u8(input.baseDecimals),
    bytes32(input.skuHash),
    u64(input.tokensPerItem),
    encodeParams(input.params),
  ]);
  return {
    tag: TAG.initReserve,
    name: 'init_reserve',
    dataHex: frame(TAG.initReserve, body),
    accounts: ['payer', 'reserve', 'quoteMint', 'baseMint', 'brandVault'],
  };
}

export function issue(input: { quoteIn: bigint }): InstructionSpec {
  return {
    tag: TAG.issue,
    name: 'issue',
    dataHex: frame(TAG.issue, u64(input.quoteIn)),
    accounts: [
      'buyer',
      'reserve',
      'quoteMint',
      'buyerQuote',
      'baseMint',
      'buyerBase',
      'quoteVault',
      'tokenProgram',
    ],
  };
}

export function redeem(input: { units: bigint }): InstructionSpec {
  return {
    tag: TAG.redeem,
    name: 'redeem',
    dataHex: frame(TAG.redeem, u64(input.units)),
    accounts: ['owner', 'reserve', 'baseMint', 'ownerBase', 'ticket', 'tokenProgram', 'quoteVault'],
  };
}

export function fulfilTicket(input: { carrierHash: Uint8Array | string }): InstructionSpec {
  return {
    tag: TAG.fulfillTicket,
    name: 'fulfil_ticket',
    dataHex: frame(TAG.fulfillTicket, bytes32(input.carrierHash)),
    accounts: ['fulfillment', 'reserve', 'ticket', 'quoteVault'],
  };
}

export function claimFees(input: {
  minBinId: number;
  maxBinId: number;
  slices?: readonly (readonly [number, number])[];
}): InstructionSpec {
  const slices = input.slices ?? [];
  if (slices.length > 8) throw new Error('at most 8 remaining-account slices');
  if (input.minBinId > input.maxBinId) throw new Error('min bin id must not exceed max bin id');
  return {
    tag: TAG.claimFees,
    name: 'claim_fees',
    dataHex: frame(
      TAG.claimFees,
      Buffer.concat([
        i32(input.minBinId),
        i32(input.maxBinId),
        u8(slices.length),
        Buffer.concat(slices.map(([type, length]) => Buffer.from([type, length]))),
      ]),
    ),
    accounts: [
      'authority',
      'reserve',
      'lbPair',
      'position',
      'reserveX',
      'reserveY',
      'userTokenX',
      'userTokenY',
      'tokenXMint',
      'tokenYMint',
      'tokenProgramX',
      'tokenProgramY',
      'memoProgram',
      'eventAuthority',
      'dlmmProgram',
      '...hooksAndBinArrays',
    ],
  };
}

export function routeFees(input: { amount: bigint }): InstructionSpec {
  return {
    tag: TAG.routeFees,
    name: 'route_fees',
    dataHex: frame(TAG.routeFees, u64(input.amount)),
    accounts: [
      'authority',
      'reserve',
      'quoteMint',
      'quoteVault',
      'brandQuoteVault',
      'opsVault',
      'brandVault',
      'tokenProgram',
    ],
  };
}

export function updateParams(input: { params: ReserveParams }): InstructionSpec {
  return {
    tag: TAG.updateParams,
    name: 'update_params',
    dataHex: frame(TAG.updateParams, encodeParams(input.params)),
    accounts: ['authority', 'reserve'],
  };
}

export function setRoles(input: { role: 'authority' | 'fulfillment' | 'attestor'; key: Uint8Array | string }): InstructionSpec {
  const roleValue = input.role === 'authority' ? 1 : input.role === 'fulfillment' ? 2 : 3;
  return {
    tag: TAG.setRoles,
    name: 'set_roles',
    dataHex: frame(TAG.setRoles, Buffer.concat([u8(roleValue), bytes32(input.key)])),
    accounts: ['authority', 'reserve'],
  };
}

export function setStatus(input: { status: number }): InstructionSpec {
  return {
    tag: TAG.setStatus,
    name: 'set_status',
    dataHex: frame(TAG.setStatus, u8(input.status)),
    accounts: ['authority', 'reserve'],
  };
}

export function addLiquidity(input: {
  amountX: bigint;
  amountY: bigint;
  activeId: number;
  maxActiveBinSlippage: number;
  minBinId: number;
  maxBinId: number;
  strategyType: number;
  parameters: Uint8Array;
  slices: readonly (readonly [number, number])[];
}): InstructionSpec {
  if (input.parameters.length !== 64) throw new Error('strategy parameters must be 64 bytes');
  if (input.slices.length > 8) throw new Error('at most 8 remaining-account slices');
  const body = Buffer.concat([
    u64(input.amountX),
    u64(input.amountY),
    i32(input.activeId),
    i32(input.maxActiveBinSlippage),
    i32(input.minBinId),
    i32(input.maxBinId),
    u8(input.strategyType),
    Buffer.from(input.parameters),
    u8(input.slices.length),
    Buffer.concat(input.slices.map(([type, length]) => Buffer.from([type, length]))),
  ]);
  return {
    tag: TAG.addLiquidity,
    name: 'add_liquidity',
    dataHex: frame(TAG.addLiquidity, body),
    accounts: [
      'authority',
      'reserve',
      'position',
      'lbPair',
      'bitmapExtension',
      'userTokenX',
      'userTokenY',
      'reserveX',
      'reserveY',
      'tokenXMint',
      'tokenYMint',
      'tokenProgramX',
      'tokenProgramY',
      'eventAuthority',
      'dlmmProgram',
      'quoteVault',
      '...binArrays',
    ],
  };
}

export function removeLiquidity(input: {
  bins: readonly { binId: number; bps: number }[];
  slices: readonly (readonly [number, number])[];
}): InstructionSpec {
  if (input.bins.length > 16) throw new Error('at most 16 bins per removal');
  const body = Buffer.concat([
    u32(input.bins.length),
    Buffer.concat(input.bins.map((bin) => Buffer.concat([i32(bin.binId), u16(bin.bps)]))),
    u8(input.slices.length),
    Buffer.concat(input.slices.map(([type, length]) => Buffer.from([type, length]))),
  ]);
  return {
    tag: TAG.removeLiquidity,
    name: 'remove_liquidity',
    dataHex: frame(TAG.removeLiquidity, body),
    accounts: [
      'authority',
      'reserve',
      'position',
      'lbPair',
      'bitmapExtension',
      'userTokenX',
      'userTokenY',
      'reserveX',
      'reserveY',
      'tokenXMint',
      'tokenYMint',
      'tokenProgramX',
      'tokenProgramY',
      'memoProgram',
      'eventAuthority',
      'dlmmProgram',
      'quoteVault',
      '...binArrays',
    ],
  };
}

export function dataOnly(tag: number, name: string, accounts: readonly string[]): InstructionSpec {
  return { tag, name, dataHex: toHex(Uint8Array.of(tag)), accounts };
}

export const NO_DATA_INSTRUCTIONS = {
  initBrandVault: (): InstructionSpec =>
    dataOnly(TAG.initBrand, 'init_brand_vault', ['payer', 'brandVault', 'quoteMint', 'shareMint', 'quoteVault']),
  setPool: (): InstructionSpec =>
    dataOnly(TAG.setPool, 'set_pool', [
      'authority',
      'reserve',
      'lbPair',
      'position',
      'quoteVault',
      'baseVault',
      'quoteMint',
      'baseMint',
      'dlmmProgram',
    ]),
  cancelTicket: (): InstructionSpec =>
    dataOnly(TAG.cancelTicket, 'cancel_ticket', [
      'owner',
      'reserve',
      'ticket',
      'baseMint',
      'ownerBase',
      'tokenProgram',
      'quoteVault',
    ]),
  refreshNav: (): InstructionSpec => dataOnly(TAG.refreshNav, 'refresh_nav', ['reserve', 'quoteVault']),
} as const;
