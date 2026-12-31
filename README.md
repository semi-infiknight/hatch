# Hatch Reserve

A launchpad for **brand reserves**: each token is a permanent claim on one sealed SKU, quoted in that brand's
tokenized stock, market-made on Meteora DLMM, and funded into physical inventory by its own trading fees.

`$SV151` generalised: pick any collector item, launch a reserve for it, and let the fee flywheel buy the item.

```
                     trading fees
  traders ──swap──▶ DLMM pool (R/SKU ⇄ $NKE) ──claim──▶ reserve quote vault
     ▲                        │                              │
     │                        │ 50% SKU                    │ 30% brand stock
     │                        ▼                              ▼
  redemption ◀── ticket ◀── physical vault ◀── procurement ──▶ brand index ($NKE sleeve)
```

## What is in the repo

| Path | Purpose |
| --- | --- |
| `programs/reserve` | Pinocchio on-chain program: reserve state, attestations, issue/redeem, fee routing, DLMM CPI |
| `crates/reserve-core` | `no_std` state layout, pricing math, policy engine shared by program and backend |
| `backend` | TypeScript control plane: oracle publisher, NAV/ratio planner, redemption ledger, HTTP API |
| `docs/ARCHITECTURE.md` | Accounts, instructions, CPI surfaces, data flow |
| `docs/ECONOMICS.md` | The invariant that makes redemption NAV-neutral, bands, worked example |
| `docs/THREAT-MODEL.md` | Attacks and the guard for each |
| `fixtures/reserve-account.hex` | Committed `Reserve` account bytes, decoded by both Rust and TypeScript tests |
| `programs/mock-token` | Minimal SPL-token-compatible program so the harness can move real tokens |
| `backend/scripts/devnet-dlmm.ts` | Devnet rehearsal of the three DLMM CPIs against a live pair (simulate first, `--send` to commit) |
| `.github/workflows/ci.yml` | fmt, clippy `-D warnings`, SBF build, Rust tests, backend typecheck + tests |
| `docs/RUNBOOK.md` | Devnet bring-up, mainnet readiness gates, fulfilment operations |

## Quickstart

```bash
cargo build-sbf --manifest-path programs/reserve/Cargo.toml
cargo build-sbf --manifest-path programs/mock-token/Cargo.toml
cargo test --workspace              # 21 example + 8 property + 1 fixture + 7 live-program tests
cargo clippy --workspace --all-targets -- -D warnings
cargo build --workspace             # host build of the on-chain program
cd backend && npm install
npx vitest run                      # payload, account layout, encoders, planner, oracle, DLMM layouts
npm run devnet:dlmm -- --program <id> --base-mint <mint>   # devnet DLMM CPI rehearsal, simulates by default
npx tsc -p tsconfig.json --noEmit   # typecheck
```

## Status

Phase 1 — contracts and control plane. The program compiles for host and SBF, the math is property-tested
(`proptest`, including the NAV-neutrality and solvency-bound invariants), and the backend both decodes the reserve
account and re-encodes every instruction, byte-verified against a fixture the Rust tests assert on.

`programs/reserve/tests/integration.rs` runs the compiled `.so` in `litesvm` against real SPL-token transfers and the
ed25519 precompile: brand and reserve creation, pool binding, signed price attestation with replay rejection, genesis
deposit, issuance priced off NAV, redemption tickets and cancellation, and the bootstrap guard on issuance.

Not yet done, in order: devnet run against the live DLMM program, Drizzle persistence behind the API,
the launch UI, and attestor bonding/slashing.
