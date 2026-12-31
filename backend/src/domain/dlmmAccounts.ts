import { BINS_PER_ARRAY } from './dlmmPlan.js';

const ALPHABET = '123456789ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz';

export function base58(bytes: Uint8Array): string {
  let value = 0n;
  for (const byte of bytes) value = value * 256n + BigInt(byte);
  let out = '';
  while (value > 0n) {
    const remainder = Number(value % 58n);
    out = ALPHABET[remainder] + out;
    value /= 58n;
  }
  for (const byte of bytes) {
    if (byte !== 0) break;
    out = '1' + out;
  }
  return out;
}

export const LB_PAIR_SIZE = 904;

export interface LbPairAccount {
  tokenXMint: string;
  tokenYMint: string;
  reserveX: string;
  reserveY: string;
  oracle: string;
  activeId: number;
  binStep: number;
}

function pubkey(bytes: Uint8Array, offset: number): string {
  return base58(bytes.subarray(offset, offset + 32));
}

function u16(bytes: Uint8Array, offset: number): number {
  return bytes[offset]! | (bytes[offset + 1]! << 8);
}

function i32(bytes: Uint8Array, offset: number): number {
  const view = new DataView(bytes.buffer, bytes.byteOffset + offset, 4);
  return view.getInt32(0, true);
}

function u64(bytes: Uint8Array, offset: number): bigint {
  const view = new DataView(bytes.buffer, bytes.byteOffset + offset, 8);
  return view.getBigUint64(0, true);
}

function u128(bytes: Uint8Array, offset: number): bigint {
  const low = u64(bytes, offset);
  const high = u64(bytes, offset + 8);
  return (high << 64n) | low;
}

export function decodeLbPair(input: Uint8Array): LbPairAccount {
  if (input.length !== LB_PAIR_SIZE) {
    throw new Error(`LbPair account is ${input.length} bytes, expected ${LB_PAIR_SIZE}`);
  }
  return {
    activeId: i32(input, 76),
    binStep: u16(input, 80),
    tokenXMint: pubkey(input, 88),
    tokenYMint: pubkey(input, 120),
    reserveX: pubkey(input, 152),
    reserveY: pubkey(input, 184),
    oracle: pubkey(input, 552),
  };
}

export const POSITION_V2_SIZE = 8120;

export interface PositionV2Account {
  lbPair: string;
  owner: string;
  lowerBinId: number;
  upperBinId: number;
  liquidityShares: bigint;
  totalClaimedFeeX: bigint;
  totalClaimedFeeY: bigint;
}

export function decodePositionV2(input: Uint8Array): PositionV2Account {
  if (input.length !== POSITION_V2_SIZE) {
    throw new Error(`PositionV2 account is ${input.length} bytes, expected ${POSITION_V2_SIZE}`);
  }
  let shares = 0n;
  for (let index = 0; index < BINS_PER_ARRAY; index += 1) shares += u128(input, 72 + index * 16);
  return {
    lbPair: pubkey(input, 8),
    owner: pubkey(input, 40),
    lowerBinId: i32(input, 7912),
    upperBinId: i32(input, 7916),
    liquidityShares: shares,
    totalClaimedFeeX: u64(input, 7928),
    totalClaimedFeeY: u64(input, 7936),
  };
}
