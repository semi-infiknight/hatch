import { readFileSync } from 'node:fs';
import { homedir } from 'node:os';
import { join } from 'node:path';
import { parseArgs } from 'node:util';

import { Connection, Keypair, PublicKey, Transaction, type TransactionInstruction } from '@solana/web3.js';

import { decodeReserve, type ReserveAccount } from '../src/domain/accounts.js';
import { decodeLbPair, decodePositionV2, type LbPairAccount, type PositionV2Account } from '../src/domain/dlmmAccounts.js';
import {
  CLAIM_FEE_ACCOUNTS,
  LIQUIDITY_FIXED_ACCOUNTS,
  REMOVE_LIQUIDITY_FIXED_ACCOUNTS,
  assertCpiBudget,
  binArrayCoverage,
  clampBinRange,
  programStrategyType,
  removalSchedule,
  resolvePoolSides,
  strategyParameters,
} from '../src/domain/dlmmPlan.js';
import { addLiquidity, claimFees, removeLiquidity, type InstructionSpec } from '../src/domain/instructions.js';

const DEVNET_GENESIS = 'EtWTRABZaYq6iMfeYKouRu166VU2xqa1wcaWoxPkrZBG';
const DLMM_PROGRAM = new PublicKey('LBUZKhRxPF3XUpBCjp4YzTKgLccjZhTSDM9YuVaPwxo');
const MEMO_PROGRAM = new PublicKey('MemoSq4gqABAXKb96qnH8TysNcWxMyWCqXgDLGmfcHr');
const RESERVE_SEED = 'reserve';
const STATUS_ACTIVE = 1;
const DEFAULT_RPC = 'https://api.devnet.solana.com';

interface Cli {
  rpc: string;
  keypair: string;
  program: string;
  baseMint: string | undefined;
  reserve: string | undefined;
  span: number;
  addBps: number;
  removeBps: number;
  strategy: string;
  singleSidedX: boolean;
  send: boolean;
  skip: Set<string>;
}

interface Context {
  connection: Connection;
  payer: Keypair;
  program: PublicKey;
  reserve: PublicKey;
  state: ReserveAccount;
  lbPair: PublicKey;
  pair: LbPairAccount;
  position: PublicKey;
  positionState: PositionV2Account;
  quoteIsX: boolean;
  minBinId: number;
  maxBinId: number;
  binIds: number[];
  binArrays: PublicKey[];
  bitmapExtension: PublicKey;
  eventAuthority: PublicKey;
  tokenProgramX: PublicKey;
  tokenProgramY: PublicKey;
  tokenXMint: PublicKey;
  tokenYMint: PublicKey;
  reserveX: PublicKey;
  reserveY: PublicKey;
  userTokenX: PublicKey;
  userTokenY: PublicKey;
}

function loadCli(): Cli {
  const { values } = parseArgs({
    options: {
      rpc: { type: 'string' },
      keypair: { type: 'string' },
      program: { type: 'string' },
      'base-mint': { type: 'string' },
      reserve: { type: 'string' },
      span: { type: 'string' },
      'add-bps': { type: 'string' },
      'remove-bps': { type: 'string' },
      strategy: { type: 'string' },
      'single-sided-x': { type: 'boolean' },
      send: { type: 'boolean' },
      skip: { type: 'string', multiple: true },
    },
    allowPositionals: false,
  });

  const program = values.program ?? process.env.HATCH_PROGRAM_ID;
  if (!program) throw new Error('--program (or HATCH_PROGRAM_ID) is required');
  if (!values['base-mint'] && !values.reserve) throw new Error('pass --base-mint or --reserve');
  const strategy = values.strategy ?? 'spot';
  programStrategyType(strategy);

  return {
    rpc: values.rpc ?? process.env.RPC_URL ?? DEFAULT_RPC,
    keypair: values.keypair ?? process.env.KEYPAIR_PATH ?? join(homedir(), '.config/solana/id.json'),
    program,
    baseMint: values['base-mint'],
    reserve: values.reserve,
    span: Number(values.span ?? 3),
    addBps: Number(values['add-bps'] ?? 1_000),
    removeBps: Number(values['remove-bps'] ?? 10_000),
    strategy,
    singleSidedX: values['single-sided-x'] ?? false,
    send: values.send ?? false,
    skip: new Set(values.skip ?? []),
  };
}

function loadKeypair(path: string): Keypair {
  const raw = JSON.parse(readFileSync(path, 'utf8')) as number[];
  return Keypair.fromSecretKey(Uint8Array.from(raw));
}

function header(text: string): void {
  console.log(`\n=== ${text}`);
}

function ok(text: string): void {
  console.log(`  ok   ${text}`);
}

function note(text: string): void {
  console.log(`  --   ${text}`);
}

function assert(condition: unknown, message: string): asserts condition {
  if (!condition) throw new Error(message);
}

function deriveBinArrays(lbPair: PublicKey, minBinId: number, maxBinId: number): PublicKey[] {
  return binArrayCoverage(minBinId, maxBinId).map((entry) => {
    const index = Buffer.alloc(8);
    index.writeBigInt64LE(BigInt(entry.index));
    return PublicKey.findProgramAddressSync([Buffer.from('bin_array'), lbPair.toBuffer(), index], DLMM_PROGRAM)[0];
  });
}

async function preflight(cli: Cli): Promise<Context> {
  const connection = new Connection(cli.rpc, 'confirmed');
  header('cluster');
  const genesis = await connection.getGenesisHash();
  assert(
    genesis === DEVNET_GENESIS,
    `refusing to run against a non-devnet cluster (genesis ${genesis}); this harness spends real value elsewhere`,
  );
  ok(`devnet via ${cli.rpc}`);

  const payer = loadKeypair(cli.keypair);
  ok(`authority ${payer.publicKey.toBase58()}`);

  const program = new PublicKey(cli.program);
  header('program');
  const programAccount = await connection.getAccountInfo(program);
  assert(programAccount, `program ${program.toBase58()} is not deployed on this cluster`);
  assert(programAccount.executable, `account ${program.toBase58()} is not executable`);
  ok(`${program.toBase58()} executable`);

  const reserve = cli.reserve
    ? new PublicKey(cli.reserve)
    : PublicKey.findProgramAddressSync(
        [Buffer.from(RESERVE_SEED), new PublicKey(assertPresent(cli.baseMint)).toBuffer()],
        program,
      )[0];

  header('reserve');
  const reserveAccount = await connection.getAccountInfo(reserve);
  assert(reserveAccount, `reserve ${reserve.toBase58()} is not initialised`);
  assert(reserveAccount.owner.equals(program), `reserve is owned by ${reserveAccount.owner.toBase58()}`);
  const state = decodeReserve(Uint8Array.from(reserveAccount.data));
  ok(`reserve ${reserve.toBase58()} decoded, ${reserveAccount.data.length} bytes`);
  assert(state.status === STATUS_ACTIVE, `reserve status is ${state.status}, expected ACTIVE`);
  assert(
    state.authority === payer.publicKey.toBase58(),
    `reserve authority is ${state.authority}, this keypair is ${payer.publicKey.toBase58()}`,
  );
  ok(`authority matches, supply ${state.supply}, inventory ${state.inventoryUnits}`);

  const lbPair = new PublicKey(state.lbPair);
  const position = new PublicKey(state.position);
  assert(!lbPair.equals(PublicKey.default), 'reserve has no DLMM pair bound, run set_pool first');
  assert(!position.equals(PublicKey.default), 'reserve has no position bound, run set_pool first');

  header('dlmm pair');
  const pairAccount = await connection.getAccountInfo(lbPair);
  assert(pairAccount, `pair ${lbPair.toBase58()} is not initialised`);
  assert(pairAccount.owner.equals(DLMM_PROGRAM), `pair is owned by ${pairAccount.owner.toBase58()}`);
  const pair = decodeLbPair(Uint8Array.from(pairAccount.data));
  const { quoteIsX } = resolvePoolSides({
    tokenX: pair.tokenXMint,
    tokenY: pair.tokenYMint,
    quoteMint: state.quoteMint,
    baseMint: state.baseMint,
  });
  ok(`${lbPair.toBase58()} binStep ${pair.binStep} active bin ${pair.activeId}`);
  ok(`token X ${pair.tokenXMint}${quoteIsX ? ' (quote)' : ' (base)'}`);
  ok(`token Y ${pair.tokenYMint}${quoteIsX ? ' (base)' : ' (quote)'}`);

  const { minBinId, maxBinId } = clampBinRange({ activeId: pair.activeId, span: cli.span });
  const binIds: number[] = [];
  for (let binId = minBinId; binId <= maxBinId; binId += 1) binIds.push(binId);
  const binArrays = deriveBinArrays(lbPair, minBinId, maxBinId);
  for (const binArray of binArrays) {
    const info = await connection.getAccountInfo(binArray);
    note(`bin array ${binArray.toBase58()} ${info ? `${info.data.length} bytes` : 'empty (no liquidity yet)'}`);
  }
  ok(`bins ${minBinId}..${maxBinId} across ${binArrays.length} bin array(s)`);

  header('position');
  const positionAccount = await connection.getAccountInfo(position);
  assert(positionAccount, `position ${position.toBase58()} is not initialised`);
  assert(
    positionAccount.owner.equals(DLMM_PROGRAM),
    `position is owned by ${positionAccount.owner.toBase58()}, not the DLMM program`,
  );
  const positionState = decodePositionV2(Uint8Array.from(positionAccount.data));
  assert(
    positionState.owner === reserve.toBase58(),
    `position owner is ${positionState.owner}, expected the reserve PDA ${reserve.toBase58()}`,
  );
  assert(positionState.lbPair === lbPair.toBase58(), `position belongs to pair ${positionState.lbPair}`);
  ok(
    `position ${position.toBase58()} range ${positionState.lowerBinId}..${positionState.upperBinId}, shares ${positionState.liquidityShares}`,
  );

  header('token programs');
  const tokenXMint = new PublicKey(pair.tokenXMint);
  const tokenYMint = new PublicKey(pair.tokenYMint);
  const mintXAccount = await connection.getAccountInfo(tokenXMint);
  const mintYAccount = await connection.getAccountInfo(tokenYMint);
  assert(mintXAccount && mintYAccount, 'pair mints are missing');
  ok(`X program ${mintXAccount.owner.toBase58()}, Y program ${mintYAccount.owner.toBase58()}`);

  const userTokenX = quoteIsX ? new PublicKey(state.quoteVault) : new PublicKey(state.baseVault);
  const userTokenY = quoteIsX ? new PublicKey(state.baseVault) : new PublicKey(state.quoteVault);
  for (const [label, vault] of [
    ['userTokenX', userTokenX],
    ['userTokenY', userTokenY],
  ] as const) {
    const info = await connection.getAccountInfo(vault);
    assert(info, `${label} ${vault.toBase58()} is not initialised`);
    const balance = await connection.getTokenAccountBalance(vault);
    ok(`${label} ${vault.toBase58()} balance ${balance.value.amount}`);
  }

  const bitmapExtension = PublicKey.findProgramAddressSync(
    [Buffer.from('bitmap'), lbPair.toBuffer()],
    DLMM_PROGRAM,
  )[0];
  if (!(await connection.getAccountInfo(bitmapExtension))) {
    note(`bitmap extension ${bitmapExtension.toBase58()} absent, passing the program id instead`);
  }

  return {
    connection,
    payer,
    program,
    reserve,
    state,
    lbPair,
    pair,
    position,
    positionState,
    quoteIsX,
    minBinId,
    maxBinId,
    binIds,
    binArrays,
    bitmapExtension,
    eventAuthority: PublicKey.findProgramAddressSync([Buffer.from('__event_authority')], DLMM_PROGRAM)[0],
    tokenProgramX: mintXAccount.owner,
    tokenProgramY: mintYAccount.owner,
    tokenXMint,
    tokenYMint,
    reserveX: new PublicKey(pair.reserveX),
    reserveY: new PublicKey(pair.reserveY),
    userTokenX,
    userTokenY,
  };
}

function assertPresent(value: string | undefined): string {
  assert(value, 'base mint is required to derive the reserve');
  return value;
}

function accountsFor(name: string, ctx: Context): { pubkey: PublicKey; isWritable: boolean; isSigner: boolean } {
  const writable = (pubkey: PublicKey) => ({ pubkey, isWritable: true, isSigner: false });
  const readonly = (pubkey: PublicKey) => ({ pubkey, isWritable: false, isSigner: false });
  switch (name) {
    case 'authority':
      return { pubkey: ctx.payer.publicKey, isWritable: true, isSigner: true };
    case 'reserve':
      return writable(ctx.reserve);
    case 'lbPair':
      return writable(ctx.lbPair);
    case 'position':
      return writable(ctx.position);
    case 'reserveX':
      return writable(ctx.reserveX);
    case 'reserveY':
      return writable(ctx.reserveY);
    case 'userTokenX':
      return writable(ctx.userTokenX);
    case 'userTokenY':
      return writable(ctx.userTokenY);
    case 'tokenXMint':
      return readonly(ctx.tokenXMint);
    case 'tokenYMint':
      return readonly(ctx.tokenYMint);
    case 'tokenProgramX':
      return readonly(ctx.tokenProgramX);
    case 'tokenProgramY':
      return readonly(ctx.tokenProgramY);
    case 'memoProgram':
      return readonly(MEMO_PROGRAM);
    case 'eventAuthority':
      return readonly(ctx.eventAuthority);
    case 'dlmmProgram':
      return readonly(DLMM_PROGRAM);
    case 'bitmapExtension':
      return readonly(ctx.bitmapExtension);
    default:
      throw new Error(`unknown account role ${name}`);
  }
}

function buildInstruction(spec: InstructionSpec, ctx: Context): TransactionInstruction {
  const metas = spec.accounts.map((name) =>
    name.startsWith('...')
      ? ctx.binArrays.map((pubkey) => ({ pubkey, isWritable: true, isSigner: false }))
      : [accountsFor(name, ctx)],
  );
  return { programId: ctx.program, keys: metas.flat(), data: Buffer.from(spec.dataHex, 'hex') };
}

async function submit(ctx: Context, label: string, instruction: TransactionInstruction, send: boolean): Promise<void> {
  header(label);
  const transaction = new Transaction().add(instruction);
  transaction.feePayer = ctx.payer.publicKey;
  const { blockhash, lastValidBlockHeight } = await ctx.connection.getLatestBlockhash('confirmed');
  transaction.recentBlockhash = blockhash;
  transaction.sign(ctx.payer);

  const simulation = await ctx.connection.simulateTransaction(transaction, []);
  for (const line of simulation.value.logs ?? []) console.log(`       ${line}`);
  if (simulation.value.err) {
    throw new Error(`${label}: simulation failed ${JSON.stringify(simulation.value.err)}`);
  }
  ok(`simulation ok, ${simulation.value.unitsConsumed ?? 0} CU`);

  if (!send) {
    note('dry run, pass --send to submit');
    return;
  }
  const signature = await ctx.connection.sendRawTransaction(transaction.serialize(), {
    skipPreflight: true,
    maxRetries: 3,
  });
  const confirmation = await ctx.connection.confirmTransaction({ signature, blockhash, lastValidBlockHeight }, 'confirmed');
  assert(!confirmation.value.err, `${label}: landed with ${JSON.stringify(confirmation.value.err)}`);
  ok(`landed ${signature}`);
}

async function tokenAmount(ctx: Context, address: PublicKey): Promise<bigint> {
  const balance = await ctx.connection.getTokenAccountBalance(address);
  return BigInt(balance.value.amount);
}

async function readState(ctx: Context): Promise<ReserveAccount> {
  const account = await ctx.connection.getAccountInfo(ctx.reserve);
  assert(account, 'reserve disappeared');
  return decodeReserve(Uint8Array.from(account.data));
}

async function readPosition(ctx: Context): Promise<PositionV2Account> {
  const account = await ctx.connection.getAccountInfo(ctx.position);
  assert(account, 'position disappeared');
  return decodePositionV2(Uint8Array.from(account.data));
}

async function runAdd(ctx: Context, cli: Cli): Promise<void> {
  const amountX = ((await tokenAmount(ctx, ctx.userTokenX)) * BigInt(cli.addBps)) / 10_000n;
  const amountY = ((await tokenAmount(ctx, ctx.userTokenY)) * BigInt(cli.addBps)) / 10_000n;
  assert(amountX > 0n || amountY > 0n, 'reserve vaults are empty, fund them before adding liquidity');

  assertCpiBudget({ fixed: LIQUIDITY_FIXED_ACCOUNTS, remaining: ctx.binArrays.length, label: 'add_liquidity' });
  const spec = addLiquidity({
    amountX,
    amountY,
    activeId: ctx.pair.activeId,
    maxActiveBinSlippage: 3,
    minBinId: ctx.minBinId,
    maxBinId: ctx.maxBinId,
    strategyType: programStrategyType(cli.strategy),
    parameters: strategyParameters(cli.singleSidedX),
    slices: [],
  });

  const before = await readPosition(ctx);
  await submit(ctx, `add_liquidity ${amountX} X / ${amountY} Y over ${ctx.minBinId}..${ctx.maxBinId}`, buildInstruction(spec, ctx), cli.send);

  if (cli.send) {
    const after = await readPosition(ctx);
    assert(
      after.liquidityShares >= before.liquidityShares,
      `position shares fell ${before.liquidityShares} -> ${after.liquidityShares}`,
    );
    ok(`shares ${before.liquidityShares} -> ${after.liquidityShares}`);
  }
}

async function runClaim(ctx: Context, cli: Cli): Promise<void> {
  assertCpiBudget({ fixed: CLAIM_FEE_ACCOUNTS, remaining: ctx.binArrays.length, label: 'claim_fees' });
  const spec = claimFees({ minBinId: ctx.minBinId, maxBinId: ctx.maxBinId, slices: [] });
  const reserveBefore = await readState(ctx);
  const positionBefore = await readPosition(ctx);
  const quoteBefore = await tokenAmount(ctx, ctx.userTokenX);
  const baseBefore = await tokenAmount(ctx, ctx.userTokenY);

  await submit(ctx, `claim_fees ${ctx.minBinId}..${ctx.maxBinId}`, buildInstruction(spec, ctx), cli.send);

  if (cli.send) {
    const reserveAfter = await readState(ctx);
    const positionAfter = await readPosition(ctx);
    const quoteDelta = (await tokenAmount(ctx, ctx.userTokenX)) - quoteBefore;
    const baseDelta = (await tokenAmount(ctx, ctx.userTokenY)) - baseBefore;
    const quoteAccrued = reserveAfter.feesQuoteAccrued - reserveBefore.feesQuoteAccrued;
    const baseAccrued = reserveAfter.feesBaseAccrued - reserveBefore.feesBaseAccrued;
    assert(quoteAccrued === quoteDelta, `fees_quote_accrued moved ${quoteAccrued}, vault moved ${quoteDelta}`);
    assert(baseAccrued === baseDelta, `fees_base_accrued moved ${baseAccrued}, vault moved ${baseDelta}`);
    assert(
      positionAfter.totalClaimedFeeX >= positionBefore.totalClaimedFeeX &&
        positionAfter.totalClaimedFeeY >= positionBefore.totalClaimedFeeY,
      'position claim counters did not move forward',
    );
    ok(`accrued quote ${quoteDelta}, base ${baseDelta} and the position counters agree`);
  }
}

async function runRemove(ctx: Context, cli: Cli): Promise<void> {
  const bins = removalSchedule(ctx.binIds, cli.removeBps);
  assertCpiBudget({ fixed: REMOVE_LIQUIDITY_FIXED_ACCOUNTS, remaining: ctx.binArrays.length, label: 'remove_liquidity' });
  const spec = removeLiquidity({ bins, slices: [] });
  const before = await readPosition(ctx);
  await submit(ctx, `remove_liquidity ${cli.removeBps} bps across ${bins.length} bin(s)`, buildInstruction(spec, ctx), cli.send);

  if (cli.send) {
    const after = await readPosition(ctx);
    assert(
      after.liquidityShares <= before.liquidityShares,
      `position shares grew ${before.liquidityShares} -> ${after.liquidityShares}`,
    );
    ok(`shares ${before.liquidityShares} -> ${after.liquidityShares}`);
  }
}

async function main(): Promise<void> {
  const cli = loadCli();
  const ctx = await preflight(cli);
  if (!cli.skip.has('add')) await runAdd(ctx, cli);
  if (!cli.skip.has('claim')) await runClaim(ctx, cli);
  if (!cli.skip.has('remove')) await runRemove(ctx, cli);
  header('done');
  note(cli.send ? 'transactions landed on devnet' : 'nothing was sent, rerun with --send to commit');
}

main().catch((error: unknown) => {
  console.error(`\nfail: ${error instanceof Error ? error.message : String(error)}`);
  process.exitCode = 1;
});
