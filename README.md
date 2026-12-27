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
| `docs/RUNBOOK.md` | Devnet bring-up, mainnet readiness gates, fulfilment operations |

## Quickstart

```bash
cargo test -p reserve-core          # pricing and policy invariants (19 tests)
cargo build -p reserve-program      # host build of the on-chain program
cd backend && npm install
npx vitest run                      # domain parity + planner tests (18 tests)
npx tsc -p tsconfig.json --noEmit   # typecheck
```

SBF build (requires Agave toolchain):

```bash
cargo build-sbf --manifest-path programs/reserve/Cargo.toml
```

## Status

Phase 1 — contracts and control plane. The program compiles for both host and SBF, the math is property-tested,
and the backend payload encoding is byte-verified against the Rust layout. Not yet done, in order:
devnet integration tests against the live DLMM program, Drizzle persistence behind the API, and the launch UI.
