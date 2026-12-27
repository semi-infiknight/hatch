import { bigint, index, integer, jsonb, pgTable, text, timestamp, uuid } from 'drizzle-orm/pg-core';

export const reserves = pgTable(
  'reserves',
  {
    id: uuid('id').primaryKey().defaultRandom(),
    cluster: text('cluster').notNull(),
    address: text('address').notNull(),
    baseMint: text('base_mint').notNull(),
    quoteMint: text('quote_mint').notNull(),
    brandVault: text('brand_vault').notNull(),
    skuHash: text('sku_hash').notNull(),
    skuName: text('sku_name').notNull(),
    brand: text('brand').notNull(),
    lbPair: text('lb_pair'),
    position: text('position'),
    status: integer('status').notNull().default(0),
    tokensPerItem: text('tokens_per_item').notNull(),
    inventoryUnits: text('inventory_units').notNull().default('0'),
    claimsUnits: text('claims_units').notNull().default('0'),
    liabilityUnits: text('liability_units').notNull().default('0'),
    supply: text('supply').notNull().default('0'),
    navQuoteQ12: text('nav_quote_q12').notNull().default('0'),
    itemPriceUsd: text('item_price_usd').notNull().default('0'),
    stockPriceUsd: text('stock_price_usd').notNull().default('0'),
    pricesTs: timestamp('prices_ts', { withTimezone: true }),
    createdAt: timestamp('created_at', { withTimezone: true }).notNull().defaultNow(),
    updatedAt: timestamp('updated_at', { withTimezone: true }).notNull().defaultNow(),
  },
  (table) => [index('reserves_base_mint_idx').on(table.baseMint)],
);

export const oraclePrints = pgTable(
  'oracle_prints',
  {
    id: uuid('id').primaryKey().defaultRandom(),
    reserve: text('reserve').notNull(),
    venue: text('venue').notNull(),
    soldPriceUsd: bigint('sold_price_usd', { mode: 'bigint' }).notNull(),
    soldAt: timestamp('sold_at', { withTimezone: true }).notNull(),
    source: text('source').notNull(),
    receiptHash: text('receipt_hash'),
    ingestedAt: timestamp('ingested_at', { withTimezone: true }).notNull().defaultNow(),
  },
  (table) => [index('oracle_prints_reserve_idx').on(table.reserve, table.soldAt)],
);

export const attestations = pgTable(
  'attestations',
  {
    id: uuid('id').primaryKey().defaultRandom(),
    reserve: text('reserve').notNull(),
    kind: integer('kind').notNull(),
    payloadHex: text('payload_hex').notNull(),
    signatureHex: text('signature_hex').notNull(),
    attestor: text('attestor').notNull(),
    nonce: bigint('nonce', { mode: 'bigint' }).notNull(),
    postedSignature: text('posted_signature'),
    postedAt: timestamp('posted_at', { withTimezone: true }),
    createdAt: timestamp('created_at', { withTimezone: true }).notNull().defaultNow(),
  },
  (table) => [index('attestations_reserve_idx').on(table.reserve, table.nonce)],
);

export const tickets = pgTable(
  'tickets',
  {
    id: uuid('id').primaryKey().defaultRandom(),
    reserve: text('reserve').notNull(),
    address: text('address').notNull(),
    owner: text('owner').notNull(),
    units: text('units').notNull(),
    tokensBurned: text('tokens_burned').notNull(),
    nonce: bigint('nonce', { mode: 'bigint' }).notNull(),
    status: text('status').notNull().default('sourced'),
    carrier: text('carrier'),
    trackingNumber: text('tracking_number'),
    serialNumbers: jsonb('serial_numbers').$type<string[]>(),
    fulfilmentSignature: text('fulfilment_signature'),
    createdAt: timestamp('created_at', { withTimezone: true }).notNull().defaultNow(),
    shippedAt: timestamp('shipped_at', { withTimezone: true }),
  },
  (table) => [index('tickets_reserve_idx').on(table.reserve, table.status)],
);

export const procurementOrders = pgTable('procurement_orders', {
  id: uuid('id').primaryKey().defaultRandom(),
  reserve: text('reserve').notNull(),
  units: text('units').notNull(),
  budgetQuote: text('budget_quote').notNull(),
  spentQuote: text('spent_quote').notNull().default('0'),
  venue: text('venue').notNull(),
  status: text('status').notNull().default('open'),
  attestationId: uuid('attestation_id'),
  createdAt: timestamp('created_at', { withTimezone: true }).notNull().defaultNow(),
});

export const poolSnapshots = pgTable('pool_snapshots', {
  id: uuid('id').primaryKey().defaultRandom(),
  reserve: text('reserve').notNull(),
  lbPair: text('lb_pair').notNull(),
  activeId: integer('active_id').notNull(),
  minBinId: integer('min_bin_id').notNull(),
  maxBinId: integer('max_bin_id').notNull(),
  quoteInPool: text('quote_in_pool').notNull(),
  baseInPool: text('base_in_pool').notNull(),
  feesQuote: text('fees_quote').notNull(),
  feesBase: text('fees_base').notNull(),
  capturedAt: timestamp('captured_at', { withTimezone: true }).notNull().defaultNow(),
});
