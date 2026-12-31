export const RESERVE_SIZE = 595;
export const TICKET_SIZE = 156;
export const BRAND_VAULT_SIZE = 176;

const hex = (bytes: Uint8Array): string => Buffer.from(bytes).toString('hex');

export interface ReserveParams {
  redeemFeeBps: number;
  issuePremiumBps: number;
  maxRatioMoveBps: number;
  skuFeeBps: number;
  brandFeeBps: number;
  opsFeeBps: number;
  maxPriceDeviationBps: number;
  ratioMin: bigint;
  ratioMax: bigint;
  mintCapQuote: bigint;
  redeemCapUnits: bigint;
  epochSecs: bigint;
  maxPriceAgeSecs: bigint;
  redemptionSlaSecs: bigint;
}

export interface ReserveAccount {
  version: number;
  bump: number;
  status: number;
  quoteDecimals: number;
  baseDecimals: number;
  authority: string;
  fulfillment: string;
  attestor: string;
  quoteMint: string;
  baseMint: string;
  brandVault: string;
  lbPair: string;
  position: string;
  quoteVault: string;
  baseVault: string;
  skuHash: string;
  itemPriceUsd: bigint;
  stockPriceUsd: bigint;
  pricesTs: bigint;
  pricesSeq: number;
  inventoryUnits: bigint;
  liabilityUnits: bigint;
  claimsUnits: bigint;
  supply: bigint;
  tokensPerItem: bigint;
  params: ReserveParams;
  epoch: number;
  epochStartTs: bigint;
  epochMintedQuote: bigint;
  epochRedeemedUnits: bigint;
  feesQuoteAccrued: bigint;
  feesBaseAccrued: bigint;
  feesBaseBurned: bigint;
  feesQuoteRoutedSku: bigint;
  feesQuoteRoutedBrand: bigint;
  feesQuoteRoutedOps: bigint;
  navQuoteQ12: bigint;
  ticketsOpened: bigint;
  redeemedUnitsTotal: bigint;
}

export function decodeReserve(input: Uint8Array): ReserveAccount {
  const buffer = Buffer.from(input);
  if (buffer.length < RESERVE_SIZE) throw new Error(`reserve account too small: ${buffer.length}`);
  let cursor = 0;
  const u8 = () => buffer.readUInt8(cursor++);
  const u16 = () => {
    const value = buffer.readUInt16LE(cursor);
    cursor += 2;
    return value;
  };
  const u32 = () => {
    const value = buffer.readUInt32LE(cursor);
    cursor += 4;
    return value;
  };
  const u64 = () => {
    const value = buffer.readBigUInt64LE(cursor);
    cursor += 8;
    return value;
  };
  const i64 = () => {
    const value = buffer.readBigInt64LE(cursor);
    cursor += 8;
    return value;
  };
  const key = () => {
    const value = hex(buffer.subarray(cursor, cursor + 32));
    cursor += 32;
    return value;
  };

  const version = u8();
  if (version !== 1) throw new Error(`unsupported reserve version ${version}`);
  const bump = u8();
  const status = u8();
  const quoteDecimals = u8();
  const baseDecimals = u8();
  const authority = key();
  const fulfillment = key();
  const attestor = key();
  const quoteMint = key();
  const baseMint = key();
  const brandVault = key();
  const lbPair = key();
  const position = key();
  const quoteVault = key();
  const baseVault = key();
  const skuHash = key();
  const itemPriceUsd = u64();
  const stockPriceUsd = u64();
  const pricesTs = i64();
  const pricesSeq = u32();
  const inventoryUnits = u64();
  const liabilityUnits = u64();
  const claimsUnits = u64();
  const supply = u64();
  const tokensPerItem = u64();
  const params: ReserveParams = {
    redeemFeeBps: u16(),
    issuePremiumBps: u16(),
    maxRatioMoveBps: u16(),
    skuFeeBps: u16(),
    brandFeeBps: u16(),
    opsFeeBps: u16(),
    maxPriceDeviationBps: u16(),
    ratioMin: u64(),
    ratioMax: u64(),
    mintCapQuote: u64(),
    redeemCapUnits: u64(),
    epochSecs: i64(),
    maxPriceAgeSecs: i64(),
    redemptionSlaSecs: i64(),
  };
  const epoch = u32();
  const epochStartTs = i64();
  const epochMintedQuote = u64();
  const epochRedeemedUnits = u64();
  const feesQuoteAccrued = u64();
  const feesBaseAccrued = u64();
  const feesBaseBurned = u64();
  const feesQuoteRoutedSku = u64();
  const feesQuoteRoutedBrand = u64();
  const feesQuoteRoutedOps = u64();
  const navQuoteQ12 = u64();
  const ticketsOpened = u64();
  const redeemedUnitsTotal = u64();

  if (cursor !== RESERVE_SIZE) throw new Error(`reserve layout drift: consumed ${cursor}`);

  return {
    version,
    bump,
    status,
    quoteDecimals,
    baseDecimals,
    authority,
    fulfillment,
    attestor,
    quoteMint,
    baseMint,
    brandVault,
    lbPair,
    position,
    quoteVault,
    baseVault,
    skuHash,
    itemPriceUsd,
    stockPriceUsd,
    pricesTs,
    pricesSeq,
    inventoryUnits,
    liabilityUnits,
    claimsUnits,
    supply,
    tokensPerItem,
    params,
    epoch,
    epochStartTs,
    epochMintedQuote,
    epochRedeemedUnits,
    feesQuoteAccrued,
    feesBaseAccrued,
    feesBaseBurned,
    feesQuoteRoutedSku,
    feesQuoteRoutedBrand,
    feesQuoteRoutedOps,
    navQuoteQ12,
    ticketsOpened,
    redeemedUnitsTotal,
  };
}

export interface TicketAccount {
  version: number;
  bump: number;
  status: number;
  reserve: string;
  owner: string;
  carrierHash: string;
  units: bigint;
  tokensBurned: bigint;
  itemPriceQuote: bigint;
  nonce: bigint;
  createdTs: bigint;
  deadlineTs: bigint;
  fulfilledTs: bigint;
}

export function decodeTicket(input: Uint8Array): TicketAccount {
  const buffer = Buffer.from(input);
  if (buffer.length < TICKET_SIZE) throw new Error(`ticket account too small: ${buffer.length}`);
  let cursor = 0;
  const version = buffer.readUInt8(cursor++);
  if (version !== 1) throw new Error(`unsupported ticket version ${version}`);
  const bump = buffer.readUInt8(cursor++);
  const status = buffer.readUInt8(cursor++);
  cursor += 1;
  const reserve = hex(buffer.subarray(cursor, (cursor += 32) - 32));
  const owner = hex(buffer.subarray(cursor, (cursor += 32) - 32));
  const carrierHash = hex(buffer.subarray(cursor, (cursor += 32) - 32));
  const units = buffer.readBigUInt64LE(cursor);
  cursor += 8;
  const tokensBurned = buffer.readBigUInt64LE(cursor);
  cursor += 8;
  const itemPriceQuote = buffer.readBigUInt64LE(cursor);
  cursor += 8;
  const nonce = buffer.readBigUInt64LE(cursor);
  cursor += 8;
  const createdTs = buffer.readBigInt64LE(cursor);
  cursor += 8;
  const deadlineTs = buffer.readBigInt64LE(cursor);
  cursor += 8;
  const fulfilledTs = buffer.readBigInt64LE(cursor);
  cursor += 8;
  if (cursor !== TICKET_SIZE) throw new Error(`ticket layout drift: consumed ${cursor}`);
  return {
    version,
    bump,
    status,
    reserve,
    owner,
    carrierHash,
    units,
    tokensBurned,
    itemPriceQuote,
    nonce,
    createdTs,
    deadlineTs,
    fulfilledTs,
  };
}
