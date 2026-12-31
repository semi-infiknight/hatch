# Threat model

| # | Attack | Cost to attacker | Guard in code |
| --- | --- | --- | --- |
| 1 | Forge a price to move NAV | forging an ed25519 signature | `attest::verify` requires the exact 108-byte payload inside the previous instruction, matching the reserve's `attestor` |
| 2 | Replay an old attestation | free | `payload.ts >= reserve.prices_ts`, monotonic `nonce`, per-update deviation cap |
| 3 | Fake inventory receipt | forging the attestor | inventory only moves through `attest_inventory` / `deposit_item`, both signature-gated; `deposit_item` mints only against an attested delta |
| 4 | Double-count a procurement receipt as growth | free | `clears_liability_units <= liability_units` and `<= inventory_delta_units`; liability is cleared before surplus counts |
| 5 | Redeem more items than exist | token cost only | `ensure_redeemable(I, C, units)`, `claims_units` reserves units at ticket creation |
| 6 | Over-promise the ratio (bank run) | free | `next_ratio` floors at `ceil(S·ITEM_SCALE/F)`, returns `SolvencyBroken` past `ratio_max` |
| 7 | Mint unbacked supply | authority key | only `issue` (against quote at cap) and `deposit_item` (against attested receipt) increase supply; both re-check `ensure_backed` |
| 8 | Burn-to-refund arbitrage | free | `cancel_ticket` remints exactly `tokens_burned` and can only run while the ticket is open |
| 9 | Swap in a hostile mint / token account | free | every mint and token account is checked against `reserve.base_mint` / `quote_mint` and the reserve PDA owner |
| 10 | Take over the reserve via CPI | free | `require_authority` / `require_key` on role-gated instructions; the reserve PDA only signs for transfers, burns and mints in its own accounts |
| 11 | Drain LP via a crafted position | free | `require_key(position, reserve.position)`, `require_key(lb_pair, reserve.lb_pair)`, `require_key(dlmm_program, DLMM_PROGRAM_ID)` |
| 12 | Fee-claim forgery | free | fees are booked from measured balance deltas, not from events |
| 13 | Fake ticket PDA | rent cost | `require_pda(["ticket", reserve, nonce])` against the expected nonce |
| 14 | Oracle staleness during a bank run | free | `ensure_price_age` gates `issue` and `redeem`; a stale feed blocks both rather than allowing a stale redemption |
| 15 | Grief the epoch counters | fees | counters only reset forward on `epoch_roll`; caps are per-epoch budgets, not redeemable balances |

## Trust statements

1. **The attestor can move NAV** (within the deviation and staleness limits) and **can attest inventory**. It cannot
   mint, burn, transfer or change roles. It should be a threshold signer set or a TEE with a bonded, slashed stake.
2. **Fulfilment can mark tickets shipped**, which decrements inventory. It cannot create tickets or move tokens.
3. **The authority can pause, re-parameterise and move liquidity.** It cannot mint to itself, cannot change a mint,
   and cannot rewrite history. Mainnet target: Squads 3-of-5 with a 48h timelock on `update_params` and `set_roles`.
4. **Nothing off-chain is trusted for accounting.** The backend produces signatures and plans; the program accepts
   only what the accounts prove.

## Known gaps

* No slashing yet: a malicious attestor can inflate inventory up to `min(epoch caps, redeem availability)`. The
  economic fix is a bonded attestor vault; the immediate fix is a capped `redeem_cap_units` plus a dispute window
  before `fulfil_ticket` finality.
* Redemption relies on the fulfilment entity actually shipping. On-chain, that is a promise enforced by inventory
  attestation; legally it is a custodial obligation and needs an entity, insurance and an SLA.
* Token-2022 transfer hooks are not exercised by the CPI path (plain `transfer`/`mint_to`/`burn`). A hook-equipped
  quote mint needs `transfer_checked` with decimals plus hook accounts before mainnet.
