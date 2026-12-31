# Runbook

## 1. Devnet bring-up

```bash
solana-keygen new -o keys/authority.json
solana-keygen new -o keys/attestor.json
solana program deploy target/deploy/reserve_program.so --program-id keys/program.json -u devnet
```

1. Create the quote mint (a 6-decimal SPL mint standing in for `$NKE`) and, per SKU, a reserve mint whose authority
   is the reserve PDA.
2. Create the reserve account at `["reserve", base_mint]`, allocate `Reserve::SIZE`, owner = program.
3. `init_reserve` with `Params::default()`, `quote_decimals = 6`, `base_decimals = 6`, `sku_hash`.
4. `init_brand_vault` for the quote mint, with a share mint and a quote vault owned by the brand PDA.
5. Create the reserve's quote and base token accounts (owner = reserve PDA).
6. Create the DLMM pair against the brand's preset, `initialize_position` at the band's bin range, then `set_pool`.
7. Fund the position with `add_liquidity` from the reserve's own accounts; this is the launch.
8. Publish the first attestation (`kind = prices`) and crank `refresh_nav`.

### Rehearsing the DLMM CPIs

`backend/scripts/devnet-dlmm.ts` drives the three hand-encoded CPIs against the deployed program and a live pair. It
simulates by default and only spends rent and fees when `--send` is passed.

```bash
cd backend && npm install
npx tsx scripts/devnet-dlmm.ts \
  --program <deployed program id> \
  --base-mint <reserve base mint> \
  --keypair keys/authority.json \
  --span 3 --add-bps 1000 --strategy spot
```

The harness refuses any cluster whose genesis hash is not devnet, then checks the reserve decodes and is `ACTIVE`, that
this keypair is its authority, that the bound pair trades the reserve's quote against its base, that the position belongs
to the reserve PDA, and that the reserve vaults are funded. It derives the bin arrays covering the band around the active
bin, budgets them against the 20-slot CPI table, and then runs:

| Phase | Instruction | Assertion after landing |
| --- | --- | --- |
| add | `add_liquidity` | position liquidity shares did not fall |
| claim | `claim_fees` | `fees_quote_accrued` and `fees_base_accrued` moved by exactly the vault deltas, DLMM claim counters agree |
| remove | `remove_liquidity` | position liquidity shares did not grow |

`--skip add`, `--skip claim`, `--skip remove` isolate one leg. `--single-sided-x` switches the strategy blob to the
one-sided flag; `--strategy curve|bidask` selects the other ImBalanced variants. Run it twice: once simulating, then with
`--send` once the logs are clean.

## 2. Mainnet readiness gates

| Gate | Requirement |
| --- | --- |
| Program | SBF build reproducible, `cargo test` green, devnet integration suite green against the live DLMM id |
| Upgrade authority | Squads 3-of-5, program upgrade timelocked; documented rollback key |
| Reserve authority | Squads 3-of-5 per reserve; `set_roles` timelocked |
| Attestor | 2-of-3 threshold or TEE, bonded, with the deviation + staleness limits set conservatively |
| Oracle | ≥ 2 venues per SKU, 14-day window, ≥ 20 trimmed samples before the first attestation |
| Caps | `mint_cap_quote` and `redeem_cap_units` configured; both default to 0, which blocks the operation |
| Legal | custody agreement for the vault, insurance, redemption SLA, and a public SKU spec hash |
| Ops | sourcing vendor + storage + carrier integrations proven on devnet with real items |
| Monitoring | alerts on: stale oracle, `SolvencyBroken`, redemption queue age, procurement balance drift, fee-claim failures |

Nothing goes live with `ratio_max` unbounded, `max_price_deviation_bps` above 3000, or an attestor that is also the
authority.

## 3. Daily operations

**Oracle.** Ingest sold prints (eBay/StockX/TCGPlayer/venue). `/plan` returns the target NAV; `/attestations` returns
the precompile instruction and the program instruction. Post them atomically, then crank `refresh_nav`.

**Fees.** `claim_fees` (authority) → `route_fees` in the same epoch. Keep the SKU share in the quote vault; only
procurement spends it, and every spend should have a `procurement_orders` row before the money moves.

**Procurement.** Buy `liability_units + surplus` items per epoch. On receipt, attest `inventory_delta_units` with
`clears_liability_units` set to the amount owed. Never attest more than the invoice supports; the liability line is
what makes the solvency report meaningful.

**Redemptions.** Watch `/tickets?status=open`, source the item, ship, record carrier + tracking, then `fulfil_ticket`
with a 32-byte carrier hash. Aged tickets are the leading indicator of a broken vault.

**Rebalancing.** `/plan` returns the target bin range and whether it drifted past tolerance. Remove and re-add the
position in one proposal; never leave the reserve un-quoted for long during volatility.

## 4. Incident playbook

| Symptom | First action |
| --- | --- |
| Oracle stale > `max_price_age_secs` | issuance/redemption already blocked; publish a fresh attestation or `set_status(PAUSED)` |
| `SolvencyBroken` on crank | `set_status(PAUSED)`, audit inventory attestations, raise `ratio_max` only after the audit |
| Redemption queue backlog | pause `redeem` via `redeem_cap_units = 0`, expedite fulfilment, publish status |
| Procurement balance drift | stop `route_fees`, reconcile invoices against `liability_units`, attest the real receipts |
| Suspicious NAV move | freeze attestor key, `set_status(PAUSED)`, replay the payload log (every attestation is stored) |
