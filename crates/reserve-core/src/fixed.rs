use crate::constants::BPS_DENOMINATOR;
use crate::error::{Error, Result};

pub fn mul_div_floor(a: u128, b: u128, c: u128) -> Result<u128> {
    if c == 0 {
        return Err(Error::DivisionByZero);
    }
    if a == 0 || b == 0 {
        return Ok(0);
    }
    let product = a.checked_mul(b).ok_or(Error::MathOverflow)?;
    Ok(product / c)
}

pub fn mul_div_ceil(a: u128, b: u128, c: u128) -> Result<u128> {
    if c == 0 {
        return Err(Error::DivisionByZero);
    }
    if a == 0 || b == 0 {
        return Ok(0);
    }
    let product = a.checked_mul(b).ok_or(Error::MathOverflow)?;
    let quotient = product / c;
    if product % c == 0 {
        Ok(quotient)
    } else {
        quotient.checked_add(1).ok_or(Error::MathOverflow)
    }
}

pub fn to_u64(value: u128) -> Result<u64> {
    u64::try_from(value).map_err(|_| Error::MathOverflow)
}

pub fn mul_div_floor_u64(a: u64, b: u64, c: u64) -> Result<u64> {
    to_u64(mul_div_floor(a as u128, b as u128, c as u128)?)
}

pub fn mul_div_ceil_u64(a: u64, b: u64, c: u64) -> Result<u64> {
    to_u64(mul_div_ceil(a as u128, b as u128, c as u128)?)
}

pub fn add_bps(value: u128, bps: u16) -> Result<u128> {
    let delta = mul_div_floor(value, bps as u128, BPS_DENOMINATOR as u128)?;
    value.checked_add(delta).ok_or(Error::MathOverflow)
}

pub fn sub_bps(value: u128, bps: u16) -> Result<u128> {
    if bps as u32 >= BPS_DENOMINATOR {
        return Ok(0);
    }
    let delta = mul_div_ceil(value, bps as u128, BPS_DENOMINATOR as u128)?;
    value.checked_sub(delta).ok_or(Error::MathOverflow)
}

pub fn div_bps_down(value: u128, bps: u16) -> Result<u128> {
    let denominator = BPS_DENOMINATOR as u128 + bps as u128;
    mul_div_floor(value, BPS_DENOMINATOR as u128, denominator)
}

pub fn div_bps_up(value: u128, bps: u16) -> Result<u128> {
    let denominator = BPS_DENOMINATOR as u128 + bps as u128;
    mul_div_ceil(value, BPS_DENOMINATOR as u128, denominator)
}

pub fn fee_part(value: u128, bps: u16) -> Result<u128> {
    mul_div_floor(value, bps as u128, BPS_DENOMINATOR as u128)
}
