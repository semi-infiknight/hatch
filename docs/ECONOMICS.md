# Economics

## Definitions

| Symbol | Meaning |
| --- | --- |
| `I` | attested inventory, in item units (1e-6 item) |
| `C` | claims outstanding (item units already redeemed, still in the vault) |
| `F = I - C` | free inventory backing the live supply |
| `S` | token supply |
| `P` | item price in **quote** tokens per whole item |
| `Q` | quote assets held by the reserve (fees + issuance proceeds) |
| `ρ` | `tokens_per_item`: tokens burned per whole item redeemed |

`P = item_price_usd * 1e6 / stock_price_usd` — the item priced in the brand's stock, not in dollars. This is the
whole point of the quote side: when `$NKE` rallies against the shoe, the shoe gets cheaper in token terms and the
reserve is a levered short on brand equity against its own product. That is a real, discloseable correlation, and it
is why the token is interesting: it is a brand-product claim, not a dollar claim.

## The core invariant

```
I * P / ITEM_SCALE            (item value, quote)
F * P / ITEM_SCALE            (item backing for live supply)
NAV  = (F * P / ITEM_SCALE + Q) / S          (quote per token)
ρ   = S * ITEM_SCALE / F                     (fully-backed ratio, rounded up)
```

With `ρ` set to the fully-backed ratio, redeeming `n` items burns `n·ρ` tokens and removes `n` items:

```
S' / F' = (S - n·ρ) / (F - n)
       = (S - n·S/F) / (F - n)
       = S/F
```

so **redemption is exactly NAV-neutral** for every remaining holder, at any size. This is the property that lets the
protocol promise "forever redeemable" without a bank-run premium: redeeming does not move the ratio in either
direction. `crates/reserve-core/tests/economics.rs::redemption_is_nav_neutral` asserts it with real numbers, and the
rounding (tokens up, units down) always leaves survivors marginally better off.

`ρ` is recomputed on every state change as `max(previous ± step, ceil(S·ITEM_SCALE/F))`, bounded by `ratio_min` and
`ratio_max`, where `step` is `max_ratio_move_bps` per epoch. The floor `ceil(S/F)` is the solvency bound: a larger
(less generous) ratio can never be more than fully backed, so the policy refuses to publish a ratio that would
over-promise items. If the bound exceeds `ratio_max`, `next_ratio` returns `SolvencyBroken` and the reserve must halt
redemption rather than quietly dilute.

## Fee flywheel

Fees land in `quote_vault` in proportion to volume, then split:

* **50% SKU** — stays in the quote vault, earmarked for procurement. Buys items. `I` grows, `F` grows, `ρ` falls,
  each token redeems for more item.
* **30% brand** — routed to `BrandVault` for the quote mint, a per-brand sleeve. Reserved stock accumulates where all
  reserves of a brand share it, so launching Nike shoe #4 deepens Nike exposure rather than fragmenting it.
* **20% ops** — fulfilment, storage, insurance, shipping float.

Because the LP position is owned by the reserve, the fee source is the same band the redemption floor defines:
arbitrage flow that keeps the price between floor and cap is the revenue.

## The band

```
floor = item_backing / (1 + redeem_fee)      (what a redeemer nets, in quote)
mid   = NAV                                   (item backing + quote assets)
cap   = NAV * (1 + issue_premium)             (primary issuance price)
```

* Trade **below floor** → buy token, redeem, sell the item: profit. Redemption is the arbitrage.
* Trade **above cap** → mint against quote. Proceeds become `liability_units`, an on-chain promise to procure that
  many items. Premium is captured as inventory budget, not as unbacked supply.
* Inside the band, the reserve's own DLMM position earns the spread.

`liability_units` is the double-entry line that keeps primary issuance honest: tokens minted against quote are backed
by cash in `quote_vault`, and the cash is owed in goods. `attest_inventory` clears liability first and only the excess
counts as fee-funded surplus, so a procurement receipt cannot be double-counted as growth.

## Worked example

A `VICE` reserve, 2,000 sealed boxes, `P = $545 / $78.15 = 6.973768 $NKE`, supply 1,000,000 tokens:

| Quantity | Value |
| --- | --- |
| `ρ` | 500,000,000 (500 tokens per box) |
| NAV | 13.947536 `$NKE`-Q12 per base unit ≈ $1.09 per token |
| floor (−300 bps) | 13.541297087 Q12 ≈ $1.058 |
| cap (+500 bps) | 14.6449128 Q12 ≈ $1.144 |

Fees buy 250 more boxes: `F = 2,250`, `ρ` target drops to 444,444,445, NAV rises ~12.5%, and every token now
redeems for 12.5% more box. That is the discount mechanism, and it only moves when inventory actually arrived.

## What can go wrong, economically

* **Oracle drift.** Item price is a 14-day trimmed TWAP of realised sold prints; a manipulated print set moves NAV.
  Guarded by per-update deviation limits, staleness checks, and the requirement that inventory receipts (not price)
  drive `ρ`.
* **Procurement lag.** `Q` in NAV means primary issuance can temporarily outrun goods. `liability_units` makes the
  gap explicit, and `nav_total_q12` counts only cash, never the promise.
* **Quote correlation.** A brand-equity rally mechanically lowers `P`. The reserve is not dollar-neutral; it is a
  product claim quoted in its maker's stock, and the docs must say so.
* **Thin markets.** A wide band means wider arbitrage but slower fee accrual. `binStep` and `max_active_bin_slippage`
  are per-reserve parameters for exactly this reason.
