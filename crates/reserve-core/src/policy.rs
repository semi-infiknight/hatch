use crate::constants::*;
use crate::error::{Error, Result};
use crate::fixed::{fee_part, mul_div_floor, mul_div_floor_u64, sub_bps, to_u64};
use crate::math::{self, tokens_per_item};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FeeSplit {
    pub sku: u64,
    pub brand: u64,
    pub ops: u64,
}

pub fn split_fees(quote: u64, sku_bps: u16, brand_bps: u16, ops_bps: u16) -> Result<FeeSplit> {
    if sku_bps as u32 + brand_bps as u32 + ops_bps as u32 != BPS_DENOMINATOR {
        return Err(Error::InvalidParam);
    }
    let brand = fee_part(quote as u128, brand_bps)?;
    let ops = fee_part(quote as u128, ops_bps)?;
    let sku = (quote as u128)
        .checked_sub(brand)
        .and_then(|v| v.checked_sub(ops))
        .ok_or(Error::MathOverflow)?;
    Ok(FeeSplit {
        sku: to_u64(sku)?,
        brand: to_u64(brand)?,
        ops: to_u64(ops)?,
    })
}

pub fn target_ratio(supply: u64, inventory_units: u64) -> Result<u64> {
    tokens_per_item(supply, inventory_units)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RatioMove {
    pub ratio: u64,
    pub target: u64,
    pub clamped: bool,
}

pub fn next_ratio(
    current: u64,
    supply: u64,
    inventory_units: u64,
    max_move_bps: u16,
    ratio_min: u64,
    ratio_max: u64,
) -> Result<RatioMove> {
    if ratio_min == 0 || ratio_min > ratio_max {
        return Err(Error::InvalidParam);
    }
    let current = current.max(1);
    if inventory_units == 0 || supply == 0 {
        return Ok(RatioMove {
            ratio: current,
            target: current,
            clamped: false,
        });
    }
    let target = target_ratio(supply, inventory_units)?;
    if target > ratio_max {
        return Err(Error::SolvencyBroken);
    }
    let desired = target.max(ratio_min).min(ratio_max);
    let step = mul_div_floor(
        current as u128,
        max_move_bps as u128,
        BPS_DENOMINATOR as u128,
    )?;
    let step = to_u64(step)?.max(1);
    let moved = if desired > current {
        current.saturating_add(step).min(desired)
    } else {
        current.saturating_sub(step).max(desired)
    };
    let ratio = moved.max(target).max(ratio_min).max(1);
    Ok(RatioMove {
        ratio,
        target,
        clamped: ratio != desired,
    })
}

pub fn ensure_backed(inventory_units: u64, supply: u64, ratio: u64) -> Result<()> {
    let covered = math::backed_supply(inventory_units, ratio)?;
    if covered < supply as u128 {
        return Err(Error::SolvencyBroken);
    }
    Ok(())
}

pub fn ensure_redeemable(inventory_units: u64, claims_units: u64, units: u64) -> Result<()> {
    if units == 0 {
        return Err(Error::ZeroAmount);
    }
    let free = math::free_units(inventory_units, claims_units);
    if units > free {
        return Err(Error::InsufficientInventory);
    }
    Ok(())
}

pub fn ensure_mint_cap(cap_quote: u64, minted_quote: u64, quote_in: u64) -> Result<()> {
    if cap_quote == 0 {
        return Err(Error::EpochCapExceeded);
    }
    let total = minted_quote
        .checked_add(quote_in)
        .ok_or(Error::MathOverflow)?;
    if total > cap_quote {
        return Err(Error::EpochCapExceeded);
    }
    Ok(())
}

pub fn ensure_redeem_cap(cap_units: u64, redeemed_units: u64, units: u64) -> Result<()> {
    if cap_units == 0 {
        return Err(Error::EpochCapExceeded);
    }
    let total = redeemed_units
        .checked_add(units)
        .ok_or(Error::MathOverflow)?;
    if total > cap_units {
        return Err(Error::EpochCapExceeded);
    }
    Ok(())
}

pub fn ensure_price_age(now: i64, prices_ts: i64, max_age_secs: i64) -> Result<()> {
    if max_age_secs <= 0 {
        return Err(Error::InvalidParam);
    }
    if prices_ts == 0 || now < prices_ts {
        return Err(Error::StaleOracle);
    }
    if now - prices_ts > max_age_secs {
        return Err(Error::StaleOracle);
    }
    Ok(())
}

pub fn ensure_price_deviation(prev: u64, next: u64, max_bps: u16) -> Result<()> {
    if next == 0 {
        return Err(Error::InvalidOracle);
    }
    if prev == 0 {
        return Ok(());
    }
    let (low, high) = if next > prev {
        (prev, next)
    } else {
        (next, prev)
    };
    let change = high - low;
    let bound = fee_part(low as u128, max_bps)?;
    if change as u128 > bound {
        return Err(Error::InvalidOracle);
    }
    Ok(())
}

pub fn ensure_premium(
    nav_q12: u128,
    quote_in: u64,
    tokens_out: u64,
    issue_premium_bps: u16,
) -> Result<()> {
    if tokens_out == 0 {
        return Err(Error::ZeroAmount);
    }
    let implied_q12 = mul_div_floor(quote_in as u128, Q12, tokens_out as u128)?;
    let floor_q12 = crate::fixed::add_bps(nav_q12, issue_premium_bps)?;
    if implied_q12 < floor_q12 {
        return Err(Error::RatioOutOfBounds);
    }
    Ok(())
}

pub fn ensure_redemption_discount(
    nav_q12: u128,
    tokens_burned: u64,
    units: u64,
    item_price_quote: u64,
    redeem_fee_bps: u16,
) -> Result<()> {
    let value = math::redeem_quote_value(units, item_price_quote, redeem_fee_bps)?;
    let implied_q12 = mul_div_floor(value as u128, Q12, tokens_burned as u128)?;
    let ceiling_q12 = crate::fixed::sub_bps(nav_q12, 0)?;
    if implied_q12 > ceiling_q12 {
        return Err(Error::RatioOutOfBounds);
    }
    Ok(())
}

pub fn discount_bps(inventory_units: u64, supply: u64) -> Result<u16> {
    if supply == 0 || inventory_units == 0 {
        return Ok(0);
    }
    let backing = mul_div_floor_u64(inventory_units, ITEM_SCALE, supply)?;
    let fill = backing.min(BPS_DENOMINATOR as u64 * 10);
    let raw = (fill as u128 * BPS_DENOMINATOR as u128) / (BPS_DENOMINATOR as u128 * 10);
    Ok(raw.min(u16::MAX as u128) as u16)
}

pub fn epoch_roll(epoch_start_ts: i64, now: i64, epoch_secs: i64) -> Result<u32> {
    if epoch_secs <= 0 {
        return Err(Error::InvalidParam);
    }
    if now < epoch_start_ts {
        return Ok(0);
    }
    let elapsed = now - epoch_start_ts;
    to_u64((elapsed / epoch_secs) as u128).map(|v| v as u32)
}

pub fn quote_value(inventory_units: u64, item_price_quote: u64) -> Result<u64> {
    let value = mul_div_floor(
        inventory_units as u128,
        item_price_quote as u128,
        ITEM_SCALE as u128,
    )?;
    to_u64(value)
}

pub fn net_asset_quote(
    inventory_units: u64,
    liability_units: u64,
    item_price_quote: u64,
) -> Result<u64> {
    let gross = quote_value(inventory_units, item_price_quote)?;
    let owed = quote_value(liability_units, item_price_quote)?;
    Ok(gross.saturating_sub(owed))
}

pub fn nav_after_supply_change(
    inventory_units: u64,
    item_price_quote: u64,
    supply: u64,
) -> Result<u64> {
    let nav = math::nav_quote_q12(inventory_units, item_price_quote, supply)?;
    to_u64(nav)
}

pub fn floor_quote(nav_q12: u128, redeem_fee_bps: u16) -> Result<u64> {
    to_u64(sub_bps(nav_q12, redeem_fee_bps)?)
}
