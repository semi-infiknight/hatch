import Fastify from 'fastify';
import { z } from 'zod';
import { computeReserve } from './domain/band.js';
import { buildEd25519Instruction, encodePayload, signPayload, type SignerKey } from './domain/attestation.js';
import { plan, type ReserveSnapshot } from './domain/planner.js';
import { decodeReserve } from './domain/accounts.js';
import { MemoryStore } from './store.js';
import { TAG } from './domain/units.js';

const attestationSchema = z.object({
  reserve: z.string().regex(/^[0-9a-fA-F]{64}$/),
  kind: z.enum(['prices', 'inventory', 'both', 'deposit']),
  itemPriceUsd: z.coerce.bigint(),
  stockPriceUsd: z.coerce.bigint(),
  inventoryDeltaUnits: z.coerce.bigint().default(0n),
  clearsLiabilityUnits: z.coerce.bigint().default(0n),
  quoteDelta: z.coerce.bigint().default(0n),
  epoch: z.number().int().nonnegative(),
  ts: z.coerce.bigint(),
  nonce: z.coerce.bigint(),
});

const snapshotSchema = z.object({
  inventoryUnits: z.coerce.bigint(),
  claimsUnits: z.coerce.bigint(),
  liabilityUnits: z.coerce.bigint(),
  supply: z.coerce.bigint(),
  tokensPerItem: z.coerce.bigint(),
  quoteAssets: z.coerce.bigint(),
  itemPriceUsd: z.coerce.bigint(),
  stockPriceUsd: z.coerce.bigint(),
  pricesTs: z.coerce.bigint(),
  redeemFeeBps: z.coerce.bigint(),
  issuePremiumBps: z.coerce.bigint(),
  maxRatioMoveBps: z.coerce.bigint(),
  ratioMin: z.coerce.bigint(),
  ratioMax: z.coerce.bigint(),
  feesQuoteAccrued: z.coerce.bigint(),
  feesQuoteRouted: z.coerce.bigint(),
  binStep: z.number().int().positive(),
  positionBins: z
    .object({ minBinId: z.number().int(), maxBinId: z.number().int(), activeId: z.number().int() })
    .nullable(),
});

export interface ServerOptions {
  attestor?: SignerKey;
  maxPriceAgeSeconds?: bigint;
  logger?: boolean;
}

export function buildServer(options: ServerOptions = {}) {
  const store = new MemoryStore();
  const maxPriceAgeSeconds = options.maxPriceAgeSeconds ?? 900n;
  const app = Fastify({ logger: options.logger ?? false });

  app.get('/health', async () => ({ ok: true, attestor: options.attestor ? 'configured' : 'absent' }));

  app.post('/reserves', async (request, reply) => {
    const body = z
      .object({
        address: z.string(),
        cluster: z.string(),
        baseMint: z.string(),
        quoteMint: z.string(),
        brand: z.string(),
        skuName: z.string(),
        skuHash: z.string(),
        tokensPerItem: z.coerce.bigint(),
      })
      .parse(request.body);
    store.putReserve({ ...body, status: 0, createdAt: new Date() });
    return reply.code(201).send({ ok: true });
  });

  app.get('/reserves', async () => ({
    reserves: store.listReserves().map((reserve) => ({ ...reserve, tokensPerItem: reserve.tokensPerItem.toString() })),
  }));

  app.post('/attestations', async (request, reply) => {
    if (!options.attestor) return reply.code(503).send({ error: 'attestor key not configured' });
    const body = attestationSchema.parse(request.body);
    const payload = encodePayload({
      reserve: Buffer.from(body.reserve, 'hex'),
      kind: body.kind,
      itemPriceUsd: body.itemPriceUsd,
      stockPriceUsd: body.stockPriceUsd,
      inventoryDeltaUnits: body.inventoryDeltaUnits,
      clearsLiabilityUnits: body.clearsLiabilityUnits,
      quoteDelta: body.quoteDelta,
      epoch: body.epoch,
      ts: body.ts,
      nonce: body.nonce,
    });
    const signature = signPayload(payload, options.attestor.secretKey);
    const ed25519 = buildEd25519Instruction(payload, signature, options.attestor.publicKey);
    const tag =
      body.kind === 'deposit'
        ? TAG.depositItem
        : body.kind === 'inventory'
          ? TAG.attestInventory
          : TAG.attestPrices;
    const instruction = new Uint8Array(1 + payload.length + signature.length);
    instruction[0] = tag;
    instruction.set(payload, 1);
    instruction.set(signature, 1 + payload.length);
    return {
      payloadHex: Buffer.from(payload).toString('hex'),
      signatureHex: Buffer.from(signature).toString('hex'),
      ed25519,
      instructionHex: Buffer.from(instruction).toString('hex'),
      instructionTag: tag,
    };
  });

  app.post('/plan', async (request) => {
    const body = snapshotSchema.parse(request.body);
    const snapshot = body as unknown as ReserveSnapshot;
    const result = plan({
      snapshot,
      nowSeconds: BigInt(Math.floor(Date.now() / 1000)),
      maxPriceAgeSeconds,
      minFeeRouteQuote: 1_000_000n,
      rebalanceToleranceBps: 2_500n,
    });
    return {
      ...result,
      math: {
        ...result.math,
        itemPriceQuote: result.math.itemPriceQuote.toString(),
        freeUnits: result.math.freeUnits.toString(),
        itemBackingQ12: result.math.itemBackingQ12.toString(),
        navQ12: result.math.navQ12.toString(),
        floorQ12: result.math.floorQ12.toString(),
        capQ12: result.math.capQ12.toString(),
        targetRatio: result.math.targetRatio.toString(),
        redemptionTokensForItem: result.math.redemptionTokensForItem.toString(),
      },
      feesToRoute: result.feesToRoute.toString(),
      nextRatio: result.nextRatio === null ? null : result.nextRatio.toString(),
    };
  });

  app.get('/nav', async (request) => {
    const query = z
      .object({
        inventoryUnits: z.coerce.bigint(),
        claimsUnits: z.coerce.bigint().default(0n),
        supply: z.coerce.bigint(),
        tokensPerItem: z.coerce.bigint(),
        quoteAssets: z.coerce.bigint().default(0n),
        itemPriceUsd: z.coerce.bigint(),
        stockPriceUsd: z.coerce.bigint(),
      })
      .parse(request.query);
    const math = computeReserve({
      ...query,
      redeemFeeBps: 300n,
      issuePremiumBps: 500n,
    });
    return {
      navQ12: math.navQ12.toString(),
      floorQ12: math.floorQ12.toString(),
      capQ12: math.capQ12.toString(),
      targetRatio: math.targetRatio.toString(),
      itemPriceQuote: math.itemPriceQuote.toString(),
    };
  });

  app.post('/tickets', async (request, reply) => {
    const body = z
      .object({
        address: z.string(),
        reserve: z.string(),
        owner: z.string(),
        units: z.coerce.bigint(),
        tokensBurned: z.coerce.bigint(),
        nonce: z.coerce.bigint(),
      })
      .parse(request.body);
    store.putTicket({ ...body, status: 'open', createdAt: new Date() });
    return reply.code(201).send({ ok: true });
  });

  app.post('/tickets/:address/ship', async (request, reply) => {
    const params = z.object({ address: z.string() }).parse(request.params);
    const body = z
      .object({ carrier: z.string(), trackingNumber: z.string() })
      .parse(request.body);
    const ticket = store.getTicket(params.address);
    if (!ticket) return reply.code(404).send({ error: 'unknown ticket' });
    store.putTicket({ ...ticket, status: 'shipped', ...body });
    return { ok: true };
  });

  app.post('/decode/reserve', async (request, reply) => {
    const body = z.object({ dataHex: z.string().regex(/^[0-9a-fA-F]+$/) }).parse(request.body);
    try {
      const reserve = decodeReserve(new Uint8Array(Buffer.from(body.dataHex, 'hex')));
      return {
        ...reserve,
        itemPriceUsd: reserve.itemPriceUsd.toString(),
        stockPriceUsd: reserve.stockPriceUsd.toString(),
        pricesTs: reserve.pricesTs.toString(),
        inventoryUnits: reserve.inventoryUnits.toString(),
        liabilityUnits: reserve.liabilityUnits.toString(),
        claimsUnits: reserve.claimsUnits.toString(),
        supply: reserve.supply.toString(),
        tokensPerItem: reserve.tokensPerItem.toString(),
        navQuoteQ12: reserve.navQuoteQ12.toString(),
        ticketsOpened: reserve.ticketsOpened.toString(),
        feesQuoteAccrued: reserve.feesQuoteAccrued.toString(),
      };
    } catch (error) {
      return reply.code(400).send({ error: error instanceof Error ? error.message : 'decode failed' });
    }
  });

  app.get('/tickets', async (request) => {
    const query = z
      .object({ status: z.enum(['open', 'sourced', 'shipped', 'cancelled']).optional() })
      .parse(request.query);
    return {
      tickets: store.listTickets(query.status).map((ticket) => ({
        ...ticket,
        units: ticket.units.toString(),
        tokensBurned: ticket.tokensBurned.toString(),
        nonce: ticket.nonce.toString(),
      })),
    };
  });

  return app;
}

if (process.env.NODE_ENV !== 'test') {
  const app = buildServer({ logger: true });
  app
    .listen({ port: Number(process.env.PORT ?? 8080), host: '127.0.0.1' })
    .catch((error) => {
      app.log.error(error);
      process.exit(1);
    });
}
