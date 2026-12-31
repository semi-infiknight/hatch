export const ITEM_SCALE = 1_000_000n;
export const USD_SCALE = 1_000_000n;
export const Q12 = 1_000_000_000_000n;
export const BPS = 10_000n;

export const ATTEST_DOMAIN = 'HATCH_ATTEST_V1';
export const ATTEST_PAYLOAD_LEN = 108;

export const KIND = {
  prices: 1,
  inventory: 2,
  both: 3,
  deposit: 4,
} as const;

export const TAG = {
  initReserve: 0,
  initBrand: 1,
  setPool: 2,
  attestPrices: 3,
  attestInventory: 4,
  depositItem: 5,
  issue: 6,
  redeem: 7,
  cancelTicket: 8,
  fulfillTicket: 9,
  claimFees: 10,
  routeFees: 11,
  refreshNav: 12,
  setStatus: 13,
  updateParams: 14,
  setRoles: 15,
  addLiquidity: 16,
  removeLiquidity: 17,
} as const;

export function mulDiv(a: bigint, b: bigint, c: bigint): bigint {
  if (c === 0n) throw new Error('division by zero');
  return (a * b) / c;
}

export function mulDivUp(a: bigint, b: bigint, c: bigint): bigint {
  if (c === 0n) throw new Error('division by zero');
  const product = a * b;
  const q = product / c;
  return product % c === 0n ? q : q + 1n;
}

export function divBps(value: bigint, bps: bigint): bigint {
  return mulDiv(value, BPS, BPS + bps);
}

export function addBps(value: bigint, bps: bigint): bigint {
  return value + mulDiv(value, bps, BPS);
}
