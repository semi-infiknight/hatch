use crate::constants::*;
use crate::error::{Error, Result};
use crate::math::{band, Band};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Params {
    pub redeem_fee_bps: u16,
    pub issue_premium_bps: u16,
    pub max_ratio_move_bps: u16,
    pub sku_fee_bps: u16,
    pub brand_fee_bps: u16,
    pub ops_fee_bps: u16,
    pub ratio_min: u64,
    pub ratio_max: u64,
    pub mint_cap_quote: u64,
    pub redeem_cap_units: u64,
    pub epoch_secs: i64,
    pub max_price_age_secs: i64,
    pub max_price_deviation_bps: u16,
    pub redemption_sla_secs: i64,
}

impl Default for Params {
    fn default() -> Self {
        Self {
            redeem_fee_bps: 300,
            issue_premium_bps: 500,
            max_ratio_move_bps: 1_000,
            sku_fee_bps: 5_000,
            brand_fee_bps: 3_000,
            ops_fee_bps: 2_000,
            ratio_min: 1,
            ratio_max: 1_000_000_000_000_000,
            mint_cap_quote: 0,
            redeem_cap_units: 0,
            epoch_secs: MAX_EPOCH_SECS,
            max_price_age_secs: MAX_PRICE_AGE_SECS,
            max_price_deviation_bps: MAX_PRICE_DEVIATION_BPS,
            redemption_sla_secs: 60 * 60 * 24 * 30,
        }
    }
}

impl Params {
    pub fn validate(&self) -> Result<()> {
        if self.redeem_fee_bps > MAX_REDEEM_FEE_BPS {
            return Err(Error::InvalidParam);
        }
        if self.issue_premium_bps > MAX_ISSUE_PREMIUM_BPS {
            return Err(Error::InvalidParam);
        }
        if self.max_ratio_move_bps == 0 || self.max_ratio_move_bps > MAX_RATIO_MOVE_BPS {
            return Err(Error::InvalidParam);
        }
        let total_fee =
            self.sku_fee_bps as u32 + self.brand_fee_bps as u32 + self.ops_fee_bps as u32;
        if total_fee != BPS_DENOMINATOR {
            return Err(Error::InvalidParam);
        }
        for part in [self.sku_fee_bps, self.brand_fee_bps, self.ops_fee_bps] {
            if part > MAX_FEE_BPS {
                return Err(Error::InvalidParam);
            }
        }
        if self.ratio_min == 0 || self.ratio_min > self.ratio_max {
            return Err(Error::InvalidParam);
        }
        if self.epoch_secs <= 0 || self.epoch_secs > MAX_EPOCH_SECS {
            return Err(Error::InvalidParam);
        }
        if self.max_price_age_secs <= 0 || self.max_price_age_secs > MAX_PRICE_AGE_SECS {
            return Err(Error::InvalidParam);
        }
        if self.max_price_deviation_bps == 0
            || self.max_price_deviation_bps > BPS_DENOMINATOR as u16
        {
            return Err(Error::InvalidParam);
        }
        if self.redemption_sla_secs <= 0 {
            return Err(Error::InvalidParam);
        }
        Ok(())
    }

    pub fn band(&self, nav_q12: u128) -> Result<Band> {
        band(nav_q12, self.redeem_fee_bps, self.issue_premium_bps)
    }
}
