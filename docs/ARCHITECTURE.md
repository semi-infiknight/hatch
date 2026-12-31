# Architecture

## Actors

| Actor | Responsibility | Key |
| --- | --- | --- |
| Reserve authority | parameters, roles, status, liquidity operations | multisig (Squads) |
| Attestor | signed item price, stock price and inventory receipts | bonded ed25519 key |
| Fulfilment | marks tickets shipped, holds the physical inventory | operating entity key |
| Keeper | permissionless cranks: `refresh_nav`, fee claims, routing, rebalancing | anyone / backend |
| Traders | swap R/SKU against the reserve's DLMM position | wallets |

The attestor and fulfilment are separate keys on purpose: the attestor can move NAV, the fulfilment can move goods.
Neither can mint unbacked supply on its own.

## Accounts

```
reserve  = PDA ["reserve", base_mint]        Reserve::SIZE = 595 bytes
ticket   = PDA ["ticket", reserve, nonce]    Ticket::SIZE  = 156 bytes
brand    = PDA ["brand", quote_mint]         BrandVault::SIZE = 176 bytes
quote_vault / base_vault = token accounts owned by the reserve PDA
```

`Reserve` carries the SKU hash, quote/base mints, DLMM pair + position, live prices, inventory/claims/liability
units, supply, the `tokens_per_item` ratio, and the full `Params` block (fees, caps, ratio bounds, epoch).

Units: item quantities are `u64` at 1e-6 item (`ITEM_SCALE`), token amounts are base units, USD is 1e-6.
All pricing is integer-only and every rounding direction is chosen against the reserve.

## Instructions

| Tag | Instruction | Signer |
| --- | --- | --- |
| 0 | `init_reserve` | payer |
| 1 | `init_brand_vault` | payer |
| 2 | `set_pool` | authority |
| 3 | `attest_prices` | attestor signature |
| 4 | `attest_inventory` | attestor signature |
| 5 | `deposit_item` | depositor + attestor (mints against attested receipt) |
| 6 | `issue` | buyer (primary mint against quote at the band cap) |
| 7 | `redeem` | owner (burns ratio + fee, opens ticket) |
| 8 | `cancel_ticket` | owner (before fulfilment, remints exactly what was burned) |
| 9 | `fulfil_ticket` | fulfilment (records carrier hash, releases inventory) |
| 10 | `claim_fees` | authority (DLMM `claim_fee2` CPI) |
| 11 | `route_fees` | authority (50/30/20 split) |
| 12 | `refresh_nav` | anyone (recomputes NAV and the ratio) |
| 13 | `set_status` | authority |
| 14 | `update_params` | authority |
| 15 | `set_roles` | authority |
| 16 | `add_liquidity` | authority (DLMM `add_liquidity_by_strategy2` CPI) |
| 17 | `remove_liquidity` | authority (DLMM `remove_liquidity2` CPI) |

Accounts are pre-created by the client (`SystemProgram` + SPL token), and the program verifies ownership,
PDA derivation, mint authority and token-account mint/owner on every use. That keeps the program free of account
creation, rent logic and Token-2022 extension handling while remaining forge-proof.

## DLMM integration

Program id `LBUZKhRxPF3XUpBCjp4YzTKgLccjZhTSDM9YuVaPwxo`. CPI is hand-encoded against the published IDL
(`dlmm 0.13.1`): anchor discriminators plus Borsh arguments, no SDK dependency on-chain.

* `claim_fee2` — 14 fixed accounts plus the bin arrays covering the claimed range as remaining accounts; the arguments
  are `min/max_bin_id` followed by an explicit `remaining_accounts_info` slice table, which the program writes even when
  it is empty because the instruction will not deserialize without it. The program measures the reserve's own token
  accounts before and after the CPI, so `fees_quote_accrued` and `fees_base_accrued` track what actually landed rather
  than trusting an event.
* `add_liquidity_by_strategy2` / `remove_liquidity2` — fixed accounts plus bin arrays passed through as remaining
  accounts, with the strategy parameters and slice descriptors supplied by the position manager. The CPI builds a
  20-slot account table (14 fixed, 6 remaining) to stay inside the 4 KiB SBF stack frame, and returns
  `InvalidArgument` when a strategy needs more bin arrays than that for a single call.

The reserve owns its position, so the LP **is** the market maker: liquidity sits in the band between the redemption
floor and the issuance cap, and rebalancing keeps it there. Fee income therefore scales with the same arbitrage
flow the band is designed to attract.

## Control plane

```
keepers ──▶ backend /plan ──▶ {refresh, ratio, route, rebalance}
attestor ──▶ backend /attestations ──▶ ed25519 precompile ix + program ix (atomic pair)
ops ──────▶ backend /tickets ──▶ sourcing → shipped ──▶ on-chain fulfil_ticket
```

The backend never holds reserve funds. It produces signed payloads, executable instruction data and the plan;
an operator keypair (or a Squads proposal) executes them.

## Why these choices

**Pinocchio over Anchor.** Account layouts are explicit byte maps in `reserve-core`, versioned and round-trip tested,
so the state is inspectable from any language and the program carries no framework weight. CPI is four handwritten
encoders instead of a generated dependency.

**Attestation via the ed25519 precompile.** The price and inventory oracle is a signature over a canonical 108-byte
payload. The program inspects the previous instruction through the instructions sysvar, checks the precompile
payload byte-for-byte, and then decodes the same bytes it verified. No oracle program, no account, no rent.

**Two-step account creation.** Every account is created and funded by the client; the program only initialises and
mutates. This removes an entire class of re-init and rent-exemption bugs from the hot path.
