use reserve_core::state::{Reserve, Ticket};
use std::path::PathBuf;

fn fixture_hex(name: &str) -> Vec<u8> {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures")
        .join(name);
    let hex = std::fs::read_to_string(path).expect("fixture file");
    let trimmed = hex.trim();
    assert_eq!(trimmed.len() % 2, 0, "fixture must be hex");
    (0..trimmed.len())
        .step_by(2)
        .map(|index| u8::from_str_radix(&trimmed[index..index + 2], 16).expect("hex pair"))
        .collect()
}

#[test]
fn committed_reserve_fixture_decodes() {
    let bytes = fixture_hex("reserve-account.hex");
    assert_eq!(bytes.len(), Reserve::SIZE);
    let reserve = Reserve::read(&bytes).unwrap();
    assert_eq!(reserve.bump, 254);
    assert_eq!(reserve.status, 1);
    assert_eq!(reserve.quote_decimals, 6);
    assert_eq!(reserve.base_decimals, 6);
    assert_eq!(reserve.authority, [1u8; 32]);
    assert_eq!(reserve.fulfillment, [2u8; 32]);
    assert_eq!(reserve.attestor, [3u8; 32]);
    assert_eq!(reserve.quote_mint, [4u8; 32]);
    assert_eq!(reserve.base_mint, [5u8; 32]);
    assert_eq!(reserve.brand_vault, [6u8; 32]);
    assert_eq!(reserve.lb_pair, [7u8; 32]);
    assert_eq!(reserve.position, [8u8; 32]);
    assert_eq!(reserve.quote_vault, [9u8; 32]);
    assert_eq!(reserve.base_vault, [10u8; 32]);
    assert_eq!(reserve.sku_hash, [11u8; 32]);
    assert_eq!(reserve.item_price_usd, 545_000_000);
    assert_eq!(reserve.stock_price_usd, 78_150_000);
    assert_eq!(reserve.prices_ts, 1_700_000_000);
    assert_eq!(reserve.prices_seq, 7);
    assert_eq!(reserve.inventory_units, 2_000_000_000);
    assert_eq!(reserve.supply, 1_000_000_000_000);
    assert_eq!(reserve.tokens_per_item, 500_000_000);
    assert_eq!(reserve.epoch, 3);
    assert_eq!(reserve.epoch_start_ts, 1_699_999_000);
    assert_eq!(reserve.fees_quote_accrued, 5_000_000);
    assert_eq!(reserve.nav_quote_q12, 13_947_536_000);
    assert_eq!(reserve.params.redeem_fee_bps, 300);
    assert_eq!(reserve.params.issue_premium_bps, 500);
    assert_eq!(reserve.params.sku_fee_bps, 5_000);
    assert_eq!(reserve.params.brand_fee_bps, 3_000);
    assert_eq!(reserve.params.ops_fee_bps, 2_000);
    assert_eq!(reserve.params.epoch_secs, 86_400);
    assert_eq!(Ticket::SIZE, 156);
}
