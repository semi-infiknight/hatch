use reserve_core::constants::*;
use reserve_core::digest::AttestPayload;
use reserve_core::fixed::*;
use reserve_core::math::*;
use reserve_core::policy::*;
use reserve_core::state::{BrandVault, Reserve, Ticket};
use reserve_core::Params;

const P_ITEM: u64 = 545_000_000;
const P_STOCK: u64 = 78_150_000;

fn demo_reserve(inventory_items: u64, supply_tokens: u64) -> (u64, u64, u64) {
    let inventory_units = inventory_items * ITEM_SCALE;
    let supply = supply_tokens * 1_000_000;
    let ratio = tokens_per_item(supply, inventory_units).unwrap();
    (inventory_units, supply, ratio)
}

#[test]
fn account_sizes_are_stable() {
    let params = Params::default();
    let reserve = Reserve::new(
        255, 6, 6, [1u8; 32], [2u8; 32], [3u8; 32], [4u8; 32], params,
    );
    let mut buf = [0u8; 1024];
    let written = reserve.write(&mut buf).unwrap();
    assert_eq!(written, Reserve::SIZE);
    assert_eq!(Reserve::SIZE, 595);
    let decoded = Reserve::read(&buf[..written]).unwrap();
    assert_eq!(decoded, reserve);

    let ticket = Ticket::new(
        1, [1u8; 32], [2u8; 32], ITEM_SCALE, 1_000_000, 6_970_000, 7, 10, 20,
    );
    let mut tbuf = [0u8; 256];
    let twritten = ticket.write(&mut tbuf).unwrap();
    assert_eq!(twritten, Ticket::SIZE);
    assert_eq!(Ticket::read(&tbuf[..twritten]).unwrap(), ticket);

    let brand = BrandVault::new(1, [1u8; 32], [2u8; 32], [3u8; 32]);
    let mut bbuf = [0u8; 256];
    let bwritten = brand.write(&mut bbuf).unwrap();
    assert_eq!(bwritten, BrandVault::SIZE);
    assert_eq!(BrandVault::read(&bbuf[..bwritten]).unwrap(), brand);
}

#[test]
fn attest_payload_is_byte_stable() {
    let payload = AttestPayload {
        reserve: [7u8; 32],
        kind: ATTEST_KIND_BOTH,
        item_price_usd: P_ITEM,
        stock_price_usd: P_STOCK,
        inventory_delta_units: 3,
        clears_liability_units: 2,
        quote_delta: 1,
        epoch: 9,
        ts: 1_700_000_000,
        nonce: 5,
    };
    let bytes = payload.encode();
    assert_eq!(bytes.len(), ATTEST_PAYLOAD_LEN);
    assert_eq!(&bytes[..15], b"HATCH_ATTEST_V1");
    assert_eq!(&bytes[15..47], &[7u8; 32]);
    assert_eq!(bytes[47], ATTEST_KIND_BOTH);
    assert_eq!(
        u64::from_le_bytes(bytes[48..56].try_into().unwrap()),
        P_ITEM
    );
    assert_eq!(
        u64::from_le_bytes(bytes[56..64].try_into().unwrap()),
        P_STOCK
    );
    assert_eq!(u64::from_le_bytes(bytes[64..72].try_into().unwrap()), 3);
    assert_eq!(u64::from_le_bytes(bytes[72..80].try_into().unwrap()), 2);
    assert_eq!(u64::from_le_bytes(bytes[80..88].try_into().unwrap()), 1);
    assert_eq!(u32::from_le_bytes(bytes[88..92].try_into().unwrap()), 9);
    assert_eq!(
        i64::from_le_bytes(bytes[92..100].try_into().unwrap()),
        1_700_000_000
    );
    assert_eq!(u64::from_le_bytes(bytes[100..108].try_into().unwrap()), 5);
    assert_eq!(AttestPayload::decode(&bytes).unwrap(), payload);
}

#[test]
fn cross_price_is_stock_denominated() {
    let quote_price = item_price_quote(P_ITEM, P_STOCK).unwrap();
    let doubled = item_price_quote(P_ITEM, P_STOCK * 2).unwrap();
    assert_eq!(quote_price / 2, doubled);
    assert_eq!(quote_price, 6_973_768);
    assert!(item_price_quote(0, P_STOCK).is_err());
    assert!(item_price_quote(P_ITEM, 0).is_err());
}

#[test]
fn nav_matches_redemption_price_at_target_ratio() {
    let (inventory_units, supply, ratio) = demo_reserve(2_000, 1_000_000);
    let quote_price = item_price_quote(P_ITEM, P_STOCK).unwrap();
    assert_eq!(ratio, 500_000_000);
    let nav = nav_quote_q12(inventory_units, quote_price, supply).unwrap();
    let redeem_price = redemption_price_q12(ratio, quote_price).unwrap();
    assert_eq!(nav, redeem_price);
    assert_eq!(nav, 13_947_536_000);
}

#[test]
fn redemption_is_nav_neutral() {
    let (inventory_units, supply, ratio) = demo_reserve(2_000, 1_000_000);
    let quote_price = item_price_quote(P_ITEM, P_STOCK).unwrap();
    let nav_before = nav_quote_q12(inventory_units, quote_price, supply).unwrap();

    let units = 37 * ITEM_SCALE;
    let burned = tokens_for_units(units, ratio).unwrap();
    let new_supply = supply - burned;
    let new_inventory = inventory_units - units;
    let nav_after = nav_quote_q12(new_inventory, quote_price, new_supply).unwrap();

    assert!(nav_after >= nav_before, "{nav_after} < {nav_before}");
    let drift = nav_after - nav_before;
    assert!(drift * 1_000_000 < nav_before, "drift too large: {drift}");
}

#[test]
fn fee_funded_inventory_raises_nav_and_deepens_ratio() {
    let (inventory_units, supply, ratio) = demo_reserve(2_000, 1_000_000);
    let quote_price = item_price_quote(P_ITEM, P_STOCK).unwrap();
    let nav_before = nav_quote_q12(inventory_units, quote_price, supply).unwrap();

    let grown = inventory_units + 250 * ITEM_SCALE;
    let nav_after = nav_quote_q12(grown, quote_price, supply).unwrap();
    assert!(nav_after > nav_before);

    let moved = next_ratio(ratio, supply, grown, 1_000, 1, u64::MAX).unwrap();
    assert!(moved.ratio < ratio);
    assert!(moved.ratio >= moved.target);
    ensure_backed(grown, supply, moved.ratio).unwrap();

    let tokens_after = tokens_for_units(grown, ratio).unwrap();
    assert!(tokens_after > supply);
}

#[test]
fn ratio_policy_never_breaks_backing() {
    let supply = 1_000_000_000_000u64;
    for inventory in [1u64, 7, 1_000, 250_000, 2_000_000_000, 400_000_000_000] {
        for current in [1u64, 500_000, 500_000_000, 900_000_000_000] {
            match next_ratio(current, supply, inventory, 5_000, 1, u64::MAX) {
                Ok(moved) => {
                    ensure_backed(inventory, supply, moved.ratio).unwrap();
                    assert!(moved.ratio >= moved.target);
                    let step = (current as u128 * 5_000) / 10_000;
                    let solvency_jump = moved.target.saturating_sub(current) as u128;
                    let allowed = step.max(1).max(solvency_jump);
                    let delta = moved.ratio.abs_diff(current) as u128;
                    assert!(delta <= allowed, "moved too far: {delta} vs {allowed}");
                }
                Err(error) => assert_eq!(error, reserve_core::Error::SolvencyBroken),
            }
        }
    }
}

#[test]
fn ratio_policy_respects_bounds() {
    let supply = 1_000_000u64;
    let inventory = 1_000 * ITEM_SCALE;
    let moved = next_ratio(10_000, supply, inventory, 5_000, 100, 1_000_000_000).unwrap();
    assert_eq!(moved.target, 1_000);
    assert_eq!(moved.ratio, 5_000);
    assert!(moved.ratio >= 100);
    assert!(moved.ratio >= moved.target);
    assert!(next_ratio(50, supply, 10, 5_000, 100, 10_000).is_err());
}

#[test]
fn band_orders_around_nav() {
    let nav = 13_947_536_000u128;
    let b = band(nav, 300, 500).unwrap();
    assert!(b.floor_q12 < b.mid_q12);
    assert!(b.cap_q12 > b.mid_q12);
    assert_eq!(b.mid_q12, nav);
    assert_eq!(b.floor_q12, 13_541_297_087);
    assert_eq!(b.cap_q12, 14_644_912_800);
    let wide = band(nav, 10_000, 0).unwrap();
    assert_eq!(wide.floor_q12, nav / 2);
}

#[test]
fn fees_split_without_leakage() {
    let split = split_fees(1_000_003, 5_000, 3_000, 2_000).unwrap();
    assert_eq!(split.sku + split.brand + split.ops, 1_000_003);
    assert_eq!(split.brand, 300_000);
    assert_eq!(split.ops, 200_000);
    assert_eq!(split.sku, 500_003);
    assert!(split_fees(1_000, 5_000, 3_000, 1_000).is_err());
}

#[test]
fn redemption_guards() {
    ensure_redeemable(2_000 * ITEM_SCALE, 500 * ITEM_SCALE, 1_500 * ITEM_SCALE).unwrap();
    assert!(ensure_redeemable(2_000 * ITEM_SCALE, 500 * ITEM_SCALE, 1_501 * ITEM_SCALE).is_err());
    assert!(ensure_redeemable(0, 0, 1).is_err());
}

#[test]
fn mint_and_redeem_caps() {
    ensure_mint_cap(1_000, 400, 600).unwrap();
    assert!(ensure_mint_cap(1_000, 400, 601).is_err());
    assert!(ensure_mint_cap(0, 0, 1).is_err());
    ensure_redeem_cap(100, 40, 60).unwrap();
    assert!(ensure_redeem_cap(100, 40, 61).is_err());
}

#[test]
fn oracle_freshness_and_deviation() {
    ensure_price_age(1_000, 950, 900).unwrap();
    assert!(ensure_price_age(1_000, 99, 900).is_err());
    assert!(ensure_price_age(1_000, 1_100, 900).is_err());
    assert!(ensure_price_age(1_000, 0, 900).is_err());
    ensure_price_deviation(100, 130, 3_000).unwrap();
    assert!(ensure_price_deviation(100, 131, 3_000).is_err());
    ensure_price_deviation(0, 42, 3_000).unwrap();
}

#[test]
fn premium_and_discount_bounds() {
    let nav = 13_947_536_000u128;
    assert!(ensure_premium(nav, 1_000_000, 70_000_000, 500).is_err());
    assert!(ensure_premium(nav, 1_000_000, 60_000_000, 500).is_ok());
    let burn = 1_000_000_000u64;
    assert!(ensure_redemption_discount(nav, burn, 2 * ITEM_SCALE, 6_973_768, 300).is_ok());
}

#[test]
fn fee_split_to_sku_and_ops_roundtrips() {
    let split = split_fees(0, 5_000, 3_000, 2_000).unwrap();
    assert_eq!(split.sku, 0);
    let split = split_fees(3, 5_000, 3_000, 2_000).unwrap();
    assert_eq!(split.sku + split.brand + split.ops, 3);
}

#[test]
fn nav_per_token_is_quote_denominated() {
    let (inventory_units, supply, _) = demo_reserve(2_000, 1_000_000);
    let quote_price = item_price_quote(P_ITEM, P_STOCK).unwrap();
    let nav = nav_quote_q12(inventory_units, quote_price, supply).unwrap();
    let usd = (nav as u128 * P_STOCK as u128) / (Q12 * USD_SCALE as u128);
    assert_eq!(usd, 1);
    let milli = (nav as u128 * P_STOCK as u128 * 1_000) / (Q12 * USD_SCALE as u128);
    assert!(milli > 1_080 && milli < 1_100, "milli={milli}");
}

#[test]
fn brand_vault_share_math() {
    let shares = shares_for_deposit(1_000, 0, 0).unwrap();
    assert_eq!(shares, 1_000);
    let shares = shares_for_deposit(1_000, 10_000, 5_000).unwrap();
    assert_eq!(shares, 2_000);
    let quote = quote_for_shares(2_000, 12_000, 6_000).unwrap();
    assert_eq!(quote, 1_000);
}

#[test]
fn mul_div_guards_overflows() {
    assert!(mul_div_floor(u128::MAX, 2, 1).is_err());
    assert_eq!(mul_div_ceil(10, 1, 3).unwrap(), 4);
    assert_eq!(mul_div_floor(10, 1, 3).unwrap(), 3);
    assert!(mul_div_floor(1, 1, 0).is_err());
    assert_eq!(sub_bps(1_000, 10_000).unwrap(), 0);
}

#[test]
fn nav_counts_item_backing_and_quote_assets() {
    let (inventory_units, supply, ratio) = demo_reserve(2_000, 1_000_000);
    let quote_price = item_price_quote(P_ITEM, P_STOCK).unwrap();
    let item_backing = nav_quote_q12(inventory_units, quote_price, supply).unwrap();
    let total = nav_total_q12(inventory_units, quote_price, 0, supply).unwrap();
    assert_eq!(total, item_backing);
    let with_cash = nav_total_q12(inventory_units, quote_price, 50_000_000_000, supply).unwrap();
    assert!(with_cash > total);

    let b = redemption_band(item_backing, with_cash, 300, 500).unwrap();
    assert!(b.floor_q12 < item_backing);
    assert!(b.mid_q12 == with_cash);
    assert!(b.cap_q12 > b.mid_q12);

    let burned = redemption_tokens(10 * ITEM_SCALE, ratio, 300).unwrap();
    let plain = tokens_for_units(10 * ITEM_SCALE, ratio).unwrap();
    assert!(burned > plain);
    assert!(burned >= plain + (plain * 300) / 10_000);
    assert_eq!(burned, 5_150_000_000);
}

#[test]
fn default_params_satisfy_the_fee_and_band_invariants() {
    Params::default().validate().unwrap();
}

#[test]
fn fee_parts_must_sum_to_the_denominator_within_the_cap() {
    let split = Params {
        sku_fee_bps: 6_000,
        brand_fee_bps: 2_000,
        ops_fee_bps: 2_000,
        ..Params::default()
    };
    split.validate().unwrap();

    let mut unbalanced = split;
    unbalanced.sku_fee_bps = 5_900;
    assert!(unbalanced.validate().is_err());

    let out_of_band = Params {
        issue_premium_bps: MAX_ISSUE_PREMIUM_BPS + 1,
        ..Params::default()
    };
    assert!(out_of_band.validate().is_err());

    let zero_move = Params {
        max_ratio_move_bps: 0,
        ..Params::default()
    };
    assert!(zero_move.validate().is_err());
}
