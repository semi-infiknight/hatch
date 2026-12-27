use proptest::prelude::*;
use reserve_core::constants::*;
use reserve_core::error::Error;
use reserve_core::math::*;
use reserve_core::policy::*;

fn item_price() -> impl Strategy<Value = u64> {
    1_000u64..1_000_000_000_000u64
}

fn supply() -> impl Strategy<Value = u64> {
    1_000_000u64..10_000_000_000_000_000u64
}

fn inventory() -> impl Strategy<Value = u64> {
    1_000u64..10_000_000_000_000u64
}

proptest! {
    #[test]
    fn nav_equals_redemption_price_at_target_ratio(
        s in supply(),
        i in inventory(),
        p in item_price(),
    ) {
        let ratio = tokens_per_item(s, i).unwrap();
        prop_assume!(ratio > 0);
        let nav = nav_quote_q12(i, p, s).unwrap();
        let redemption = redemption_price_q12(ratio, p).unwrap();
        let larger = nav.max(redemption);
        let gap = nav.abs_diff(redemption);
        let ratio = ratio as u128;
        prop_assert!(
            gap * ratio <= larger + 2 * ratio,
            "nav={nav} redemption={redemption} ratio={ratio}"
        );
    }

    #[test]
    fn redemption_never_lowers_nav(
        s in supply(),
        i in inventory(),
        p in item_price(),
        fraction in 1u64..1_000u64,
    ) {
        let ratio = tokens_per_item(s, i).unwrap();
        let nav_before = nav_quote_q12(i, p, s).unwrap();
        let units = (i / 1_000).saturating_mul(fraction).min(i);
        prop_assume!(units > 0 && units < i);

        let burned = tokens_for_units(units, ratio).unwrap();
        prop_assume!(burned > 0 && burned < s);

        let nav_after = nav_quote_q12(i - units, p, s - burned).unwrap();
        prop_assert!(nav_after + 1 >= nav_before, "before={nav_before} after={nav_after}");
    }

    #[test]
    fn ratio_policy_never_publishes_an_unbacked_ratio(
        s in supply(),
        i in inventory(),
        current in 1u64..1_000_000_000_000_000_000u64,
        move_bps in 1u16..5_000u16,
    ) {
        match next_ratio(current, s, i, move_bps, 1, u64::MAX) {
            Ok(moved) => {
                prop_assert!(moved.ratio >= moved.target);
                prop_assert!(backed_supply(i, moved.ratio).unwrap() >= s as u128);
                ensure_backed(i, s, moved.ratio).unwrap();
                let step = (current as u128 * move_bps as u128) / 10_000;
                let jump = moved.target.saturating_sub(current) as u128;
                let delta = moved.ratio.abs_diff(current) as u128;
                prop_assert!(delta <= step.max(1).max(jump));
            }
            Err(error) => prop_assert_eq!(error, Error::SolvencyBroken),
        }
    }

    #[test]
    fn band_brackets_nav(nav in 1u128..1_000_000_000_000_000_000u128, fee in 0u16..1_000u16, premium in 0u16..5_000u16) {
        let b = band(nav, fee, premium).unwrap();
        prop_assert!(b.floor_q12 <= b.mid_q12);
        prop_assert!(b.mid_q12 <= b.cap_q12);
        prop_assert_eq!(b.mid_q12, nav);
    }

    #[test]
    fn fee_split_conserves_the_whole_amount(
        amount in 0u64..1_000_000_000_000_000u64,
        sku in 0u16..10_000u16,
        ops in 0u16..10_000u16,
    ) {
        let brand = 10_000u16.saturating_sub(sku).saturating_sub(ops);
        prop_assume!(sku as u32 + brand as u32 + ops as u32 == BPS_DENOMINATOR);
        let split = split_fees(amount, sku, brand, ops).unwrap();
        prop_assert_eq!(split.sku + split.brand + split.ops, amount);
        prop_assert!(split.sku <= amount);
    }

    #[test]
    fn rounding_always_favours_the_reserve(
        units in 1u64..1_000_000_000_000u64,
        ratio in 1u64..1_000_000_000_000u64,
        fee_bps in 0u16..1_000u16,
    ) {
        let tokens = redemption_tokens(units, ratio, fee_bps).unwrap();
        let plain = tokens_for_units(units, ratio).unwrap();
        prop_assert!(tokens >= plain, "fee-adjusted burn must not be cheaper");
        prop_assert!(units_for_tokens(tokens, ratio).unwrap() >= units);
    }

    #[test]
    fn nav_is_monotone_in_inventory(
        s in supply(),
        i1 in inventory(),
        i2 in inventory(),
        p in item_price(),
        q in 0u64..1_000_000_000_000u64,
    ) {
        let (low, high) = if i1 <= i2 { (i1, i2) } else { (i2, i1) };
        let a = nav_total_q12(low, p, q, s).unwrap();
        let b = nav_total_q12(high, p, q, s).unwrap();
        prop_assert!(b >= a);
    }

    #[test]
    fn cross_price_tracks_the_stock(stock in 1_000u64..1_000_000_000_000u64, item in 1_000u64..1_000_000_000_000u64) {
        let base = item_price_quote(item, stock).unwrap();
        let doubled = item_price_quote(item, stock.saturating_mul(2)).unwrap();
        prop_assert!(doubled <= base / 2 + 1);
        prop_assert!(doubled * 2 >= base.saturating_sub(1));
    }
}
