use crate::constants::{BPS_DENOMINATOR, ITEM_SCALE, Q12, USD_SCALE};
use crate::error::{Error, Result};
use crate::fixed::{
    add_bps, div_bps_down, fee_part, mul_div_ceil, mul_div_ceil_u64, mul_div_floor,
    mul_div_floor_u64, sub_bps, to_u64,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Band {
    pub floor_q12: u128,
    pub mid_q12: u128,
    pub cap_q12: u128,
}

pub fn item_price_quote(item_price_usd: u64, stock_price_usd: u64) -> Result<u64> {
    if item_price_usd == 0 || stock_price_usd == 0 {
        return Err(Error::InvalidOracle);
    }
    mul_div_floor_u64(item_price_usd, USD_SCALE, stock_price_usd)
}

pub fn nav_quote_q12(inventory_units: u64, item_price_quote: u64, supply: u64) -> Result<u128> {
    if supply == 0 {
        return Err(Error::ZeroAmount);
    }
    if inventory_units == 0 || item_price_quote == 0 {
        return Ok(0);
    }
    let total_quote = mul_div_floor(
        inventory_units as u128,
        item_price_quote as u128,
        ITEM_SCALE as u128,
    )?;
    mul_div_floor(total_quote, Q12, supply as u128)
}

pub fn tokens_per_item(supply: u64, inventory_units: u64) -> Result<u64> {
    if inventory_units == 0 {
        return Err(Error::InsufficientInventory);
    }
    if supply == 0 {
        return Ok(1);
    }
    let ratio = mul_div_ceil_u64(supply, ITEM_SCALE, inventory_units)?;
    Ok(ratio.max(1))
}

pub fn tokens_for_units(units: u64, tokens_per_item: u64) -> Result<u64> {
    if tokens_per_item == 0 {
        return Err(Error::InvalidParam);
    }
    if units == 0 {
        return Ok(0);
    }
    mul_div_ceil_u64(units, tokens_per_item, ITEM_SCALE)
}

pub fn units_for_tokens(tokens: u64, tokens_per_item: u64) -> Result<u64> {
    if tokens_per_item == 0 {
        return Err(Error::InvalidParam);
    }
    if tokens == 0 {
        return Ok(0);
    }
    mul_div_floor_u64(tokens, ITEM_SCALE, tokens_per_item)
}

pub fn redemption_price_q12(tokens_per_item: u64, item_price_quote: u64) -> Result<u128> {
    if tokens_per_item == 0 {
        return Err(Error::InvalidParam);
    }
    if item_price_quote == 0 {
        return Ok(0);
    }
    mul_div_floor(item_price_quote as u128, Q12, tokens_per_item as u128)
}

pub fn band(nav_q12: u128, redeem_fee_bps: u16, issue_premium_bps: u16) -> Result<Band> {
    let floor_q12 = div_bps_down(nav_q12, redeem_fee_bps)?;
    let cap_q12 = add_bps(nav_q12, issue_premium_bps)?;
    Ok(Band {
        floor_q12,
        mid_q12: nav_q12,
        cap_q12,
    })
}

pub fn redemption_band(
    item_backing_q12: u128,
    nav_total_q12: u128,
    redeem_fee_bps: u16,
    issue_premium_bps: u16,
) -> Result<Band> {
    Ok(Band {
        floor_q12: div_bps_down(item_backing_q12, redeem_fee_bps)?,
        mid_q12: nav_total_q12,
        cap_q12: add_bps(nav_total_q12, issue_premium_bps)?,
    })
}

pub fn nav_total_q12(
    free_units: u64,
    item_price_quote: u64,
    quote_assets: u64,
    supply: u64,
) -> Result<u128> {
    if supply == 0 {
        return Err(Error::ZeroAmount);
    }
    let item_value = mul_div_floor(
        free_units as u128,
        item_price_quote as u128,
        ITEM_SCALE as u128,
    )?;
    let total = item_value
        .checked_add(quote_assets as u128)
        .ok_or(Error::MathOverflow)?;
    mul_div_floor(total, Q12, supply as u128)
}

pub fn redeem_quote_value(units: u64, item_price_quote: u64, redeem_fee_bps: u16) -> Result<u64> {
    let gross = mul_div_floor(units as u128, item_price_quote as u128, ITEM_SCALE as u128)?;
    to_u64(sub_bps(gross, redeem_fee_bps)?)
}

pub fn redemption_tokens(units: u64, tokens_per_item: u64, redeem_fee_bps: u16) -> Result<u64> {
    if units == 0 {
        return Err(Error::ZeroAmount);
    }
    if tokens_per_item == 0 {
        return Err(Error::InvalidParam);
    }
    let numerator = (units as u128)
        .checked_mul(tokens_per_item as u128)
        .ok_or(Error::MathOverflow)?;
    let denominator = (ITEM_SCALE as u128) * (BPS_DENOMINATOR as u128);
    let fee_adjusted = numerator
        .checked_mul(BPS_DENOMINATOR as u128 + redeem_fee_bps as u128)
        .ok_or(Error::MathOverflow)?;
    to_u64(mul_div_ceil(fee_adjusted, 1, denominator)?)
}

pub fn units_for_quote(quote_in: u64, item_price_quote: u64) -> Result<u64> {
    if item_price_quote == 0 {
        return Err(Error::InvalidOracle);
    }
    mul_div_floor_u64(quote_in, ITEM_SCALE, item_price_quote)
}

pub fn redemption_fee_quote(units: u64, item_price_quote: u64, redeem_fee_bps: u16) -> Result<u64> {
    let gross = mul_div_floor(units as u128, item_price_quote as u128, ITEM_SCALE as u128)?;
    to_u64(fee_part(gross, redeem_fee_bps)?)
}

pub fn free_units(inventory_units: u64, claims_units: u64) -> u64 {
    inventory_units.saturating_sub(claims_units)
}

pub fn backed_supply(inventory_units: u64, tokens_per_item: u64) -> Result<u64> {
    if tokens_per_item == 0 {
        return Err(Error::InvalidParam);
    }
    mul_div_floor_u64(inventory_units, tokens_per_item, ITEM_SCALE)
}

pub fn backing_bps(inventory_units: u64, supply: u64, tokens_per_item: u64) -> Result<u64> {
    if supply == 0 {
        return Ok(BPS_DENOMINATOR as u64);
    }
    let covered = mul_div_floor(
        inventory_units as u128,
        tokens_per_item as u128,
        ITEM_SCALE as u128,
    )?;
    to_u64(mul_div_floor(
        covered,
        BPS_DENOMINATOR as u128,
        supply as u128,
    )?)
}

pub fn liability_adjusted_inventory(inventory_units: u64, liability_units: u64) -> u64 {
    inventory_units.saturating_sub(liability_units)
}

pub fn shares_for_deposit(quote_in: u64, total_shares: u64, nav_quote: u64) -> Result<u64> {
    if quote_in == 0 {
        return Err(Error::ZeroAmount);
    }
    if total_shares == 0 || nav_quote == 0 {
        return Ok(quote_in);
    }
    mul_div_floor_u64(quote_in, total_shares, nav_quote)
}

pub fn quote_for_shares(shares: u64, total_shares: u64, nav_quote: u64) -> Result<u64> {
    if shares == 0 {
        return Err(Error::ZeroAmount);
    }
    if total_shares == 0 {
        return Ok(0);
    }
    mul_div_floor_u64(shares, nav_quote, total_shares)
}

pub fn ceil_div(a: u128, b: u128) -> Result<u128> {
    mul_div_ceil(a, 1, b)
}
