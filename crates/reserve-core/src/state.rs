use crate::codec::{Reader, Writer};
use crate::constants::*;
use crate::error::{Error, Result};
use crate::params::Params;

const PARAM_BYTES: usize = 7 * 2 + 4 * 8 + 3 * 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Reserve {
    pub version: u8,
    pub bump: u8,
    pub status: u8,
    pub quote_decimals: u8,
    pub base_decimals: u8,
    pub authority: [u8; 32],
    pub fulfillment: [u8; 32],
    pub attestor: [u8; 32],
    pub quote_mint: [u8; 32],
    pub base_mint: [u8; 32],
    pub brand_vault: [u8; 32],
    pub lb_pair: [u8; 32],
    pub position: [u8; 32],
    pub quote_vault: [u8; 32],
    pub base_vault: [u8; 32],
    pub sku_hash: [u8; 32],
    pub item_price_usd: u64,
    pub stock_price_usd: u64,
    pub prices_ts: i64,
    pub prices_seq: u32,
    pub inventory_units: u64,
    pub liability_units: u64,
    pub claims_units: u64,
    pub supply: u64,
    pub tokens_per_item: u64,
    pub params: Params,
    pub epoch: u32,
    pub epoch_start_ts: i64,
    pub epoch_minted_quote: u64,
    pub epoch_redeemed_units: u64,
    pub fees_quote_accrued: u64,
    pub fees_base_accrued: u64,
    pub fees_base_burned: u64,
    pub fees_quote_routed_sku: u64,
    pub fees_quote_routed_brand: u64,
    pub fees_quote_routed_ops: u64,
    pub nav_quote_q12: u64,
    pub tickets_opened: u64,
    pub redeemed_units_total: u64,
}

impl Reserve {
    pub const SIZE: usize = 5 + 32 * 11 + 8 * 2 + 8 + 4 + 8 * 5 + PARAM_BYTES + 28 + 8 * 9;

    #[allow(clippy::too_many_arguments)]
    pub fn new(
        bump: u8,
        quote_decimals: u8,
        base_decimals: u8,
        quote_mint: [u8; 32],
        base_mint: [u8; 32],
        sku_hash: [u8; 32],
        authority: [u8; 32],
        params: Params,
    ) -> Self {
        Self {
            version: RESERVE_VERSION,
            bump,
            status: STATUS_INIT,
            quote_decimals,
            base_decimals,
            authority,
            fulfillment: authority,
            attestor: authority,
            quote_mint,
            base_mint,
            brand_vault: [0u8; 32],
            lb_pair: [0u8; 32],
            position: [0u8; 32],
            quote_vault: [0u8; 32],
            base_vault: [0u8; 32],
            sku_hash,
            item_price_usd: 0,
            stock_price_usd: 0,
            prices_ts: 0,
            prices_seq: 0,
            inventory_units: 0,
            liability_units: 0,
            claims_units: 0,
            supply: 0,
            tokens_per_item: 1,
            params,
            epoch: 0,
            epoch_start_ts: 0,
            epoch_minted_quote: 0,
            epoch_redeemed_units: 0,
            fees_quote_accrued: 0,
            fees_base_accrued: 0,
            fees_base_burned: 0,
            fees_quote_routed_sku: 0,
            fees_quote_routed_brand: 0,
            fees_quote_routed_ops: 0,
            nav_quote_q12: 0,
            tickets_opened: 0,
            redeemed_units_total: 0,
        }
    }

    pub fn is_active(&self) -> bool {
        self.status == STATUS_ACTIVE
    }

    pub fn write(&self, buf: &mut [u8]) -> Result<usize> {
        let mut w = Writer::new(buf);
        w.u8(self.version)?;
        w.u8(self.bump)?;
        w.u8(self.status)?;
        w.u8(self.quote_decimals)?;
        w.u8(self.base_decimals)?;
        w.fixed(&self.authority)?;
        w.fixed(&self.fulfillment)?;
        w.fixed(&self.attestor)?;
        w.fixed(&self.quote_mint)?;
        w.fixed(&self.base_mint)?;
        w.fixed(&self.brand_vault)?;
        w.fixed(&self.lb_pair)?;
        w.fixed(&self.position)?;
        w.fixed(&self.quote_vault)?;
        w.fixed(&self.base_vault)?;
        w.fixed(&self.sku_hash)?;
        w.u64(self.item_price_usd)?;
        w.u64(self.stock_price_usd)?;
        w.i64(self.prices_ts)?;
        w.u32(self.prices_seq)?;
        w.u64(self.inventory_units)?;
        w.u64(self.liability_units)?;
        w.u64(self.claims_units)?;
        w.u64(self.supply)?;
        w.u64(self.tokens_per_item)?;
        write_params(&mut w, &self.params)?;
        w.u32(self.epoch)?;
        w.i64(self.epoch_start_ts)?;
        w.u64(self.epoch_minted_quote)?;
        w.u64(self.epoch_redeemed_units)?;
        w.u64(self.fees_quote_accrued)?;
        w.u64(self.fees_base_accrued)?;
        w.u64(self.fees_base_burned)?;
        w.u64(self.fees_quote_routed_sku)?;
        w.u64(self.fees_quote_routed_brand)?;
        w.u64(self.fees_quote_routed_ops)?;
        w.u64(self.nav_quote_q12)?;
        w.u64(self.tickets_opened)?;
        w.u64(self.redeemed_units_total)?;
        Ok(w.position())
    }

    pub fn read(bytes: &[u8]) -> Result<Self> {
        let mut r = Reader::new(bytes);
        let out = Self {
            version: r.u8()?,
            bump: r.u8()?,
            status: r.u8()?,
            quote_decimals: r.u8()?,
            base_decimals: r.u8()?,
            authority: r.fixed()?,
            fulfillment: r.fixed()?,
            attestor: r.fixed()?,
            quote_mint: r.fixed()?,
            base_mint: r.fixed()?,
            brand_vault: r.fixed()?,
            lb_pair: r.fixed()?,
            position: r.fixed()?,
            quote_vault: r.fixed()?,
            base_vault: r.fixed()?,
            sku_hash: r.fixed()?,
            item_price_usd: r.u64()?,
            stock_price_usd: r.u64()?,
            prices_ts: r.i64()?,
            prices_seq: r.u32()?,
            inventory_units: r.u64()?,
            liability_units: r.u64()?,
            claims_units: r.u64()?,
            supply: r.u64()?,
            tokens_per_item: r.u64()?,
            params: read_params(&mut r)?,
            epoch: r.u32()?,
            epoch_start_ts: r.i64()?,
            epoch_minted_quote: r.u64()?,
            epoch_redeemed_units: r.u64()?,
            fees_quote_accrued: r.u64()?,
            fees_base_accrued: r.u64()?,
            fees_base_burned: r.u64()?,
            fees_quote_routed_sku: r.u64()?,
            fees_quote_routed_brand: r.u64()?,
            fees_quote_routed_ops: r.u64()?,
            nav_quote_q12: r.u64()?,
            tickets_opened: r.u64()?,
            redeemed_units_total: r.u64()?,
        };
        if out.version != RESERVE_VERSION {
            return Err(Error::InvalidAccount);
        }
        Ok(out)
    }
}

fn write_params(w: &mut Writer<'_>, p: &Params) -> Result<()> {
    w.u16(p.redeem_fee_bps)?;
    w.u16(p.issue_premium_bps)?;
    w.u16(p.max_ratio_move_bps)?;
    w.u16(p.sku_fee_bps)?;
    w.u16(p.brand_fee_bps)?;
    w.u16(p.ops_fee_bps)?;
    w.u16(p.max_price_deviation_bps)?;
    w.u64(p.ratio_min)?;
    w.u64(p.ratio_max)?;
    w.u64(p.mint_cap_quote)?;
    w.u64(p.redeem_cap_units)?;
    w.i64(p.epoch_secs)?;
    w.i64(p.max_price_age_secs)?;
    w.i64(p.redemption_sla_secs)?;
    Ok(())
}

fn read_params(r: &mut Reader<'_>) -> Result<Params> {
    Ok(Params {
        redeem_fee_bps: r.u16()?,
        issue_premium_bps: r.u16()?,
        max_ratio_move_bps: r.u16()?,
        sku_fee_bps: r.u16()?,
        brand_fee_bps: r.u16()?,
        ops_fee_bps: r.u16()?,
        max_price_deviation_bps: r.u16()?,
        ratio_min: r.u64()?,
        ratio_max: r.u64()?,
        mint_cap_quote: r.u64()?,
        redeem_cap_units: r.u64()?,
        epoch_secs: r.i64()?,
        max_price_age_secs: r.i64()?,
        redemption_sla_secs: r.i64()?,
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ticket {
    pub version: u8,
    pub bump: u8,
    pub status: u8,
    pub reserved: u8,
    pub reserve: [u8; 32],
    pub owner: [u8; 32],
    pub carrier_hash: [u8; 32],
    pub units: u64,
    pub tokens_burned: u64,
    pub item_price_quote: u64,
    pub nonce: u64,
    pub created_ts: i64,
    pub deadline_ts: i64,
    pub fulfilled_ts: i64,
}

impl Ticket {
    pub const SIZE: usize = 4 + 32 * 3 + 8 * 4 + 8 * 3;

    #[allow(clippy::too_many_arguments)]
    pub fn new(
        bump: u8,
        reserve: [u8; 32],
        owner: [u8; 32],
        units: u64,
        tokens_burned: u64,
        item_price_quote: u64,
        nonce: u64,
        created_ts: i64,
        deadline_ts: i64,
    ) -> Self {
        Self {
            version: TICKET_VERSION,
            bump,
            status: TICKET_OPEN,
            reserved: 0,
            reserve,
            owner,
            carrier_hash: [0u8; 32],
            units,
            tokens_burned,
            item_price_quote,
            nonce,
            created_ts,
            deadline_ts,
            fulfilled_ts: 0,
        }
    }

    pub fn is_open(&self) -> bool {
        self.status == TICKET_OPEN
    }

    pub fn write(&self, buf: &mut [u8]) -> Result<usize> {
        let mut w = Writer::new(buf);
        w.u8(self.version)?;
        w.u8(self.bump)?;
        w.u8(self.status)?;
        w.u8(self.reserved)?;
        w.fixed(&self.reserve)?;
        w.fixed(&self.owner)?;
        w.fixed(&self.carrier_hash)?;
        w.u64(self.units)?;
        w.u64(self.tokens_burned)?;
        w.u64(self.item_price_quote)?;
        w.u64(self.nonce)?;
        w.i64(self.created_ts)?;
        w.i64(self.deadline_ts)?;
        w.i64(self.fulfilled_ts)?;
        Ok(w.position())
    }

    pub fn read(bytes: &[u8]) -> Result<Self> {
        let mut r = Reader::new(bytes);
        let out = Self {
            version: r.u8()?,
            bump: r.u8()?,
            status: r.u8()?,
            reserved: r.u8()?,
            reserve: r.fixed()?,
            owner: r.fixed()?,
            carrier_hash: r.fixed()?,
            units: r.u64()?,
            tokens_burned: r.u64()?,
            item_price_quote: r.u64()?,
            nonce: r.u64()?,
            created_ts: r.i64()?,
            deadline_ts: r.i64()?,
            fulfilled_ts: r.i64()?,
        };
        if out.version != TICKET_VERSION {
            return Err(Error::InvalidAccount);
        }
        Ok(out)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BrandVault {
    pub version: u8,
    pub bump: u8,
    pub status: u8,
    pub reserved: u8,
    pub authority: [u8; 32],
    pub quote_mint: [u8; 32],
    pub share_mint: [u8; 32],
    pub quote_vault: [u8; 32],
    pub total_shares: u64,
    pub nav_quote: u64,
    pub fees_quote: u64,
    pub reserve_count: u32,
    pub created_ts: i64,
    pub last_deposit_ts: i64,
}

impl BrandVault {
    pub const SIZE: usize = 4 + 32 * 4 + 8 * 3 + 4 + 8 * 2;

    pub fn new(bump: u8, authority: [u8; 32], quote_mint: [u8; 32], share_mint: [u8; 32]) -> Self {
        Self {
            version: BRAND_VERSION,
            bump,
            status: STATUS_ACTIVE,
            reserved: 0,
            authority,
            quote_mint,
            share_mint,
            quote_vault: [0u8; 32],
            total_shares: 0,
            nav_quote: 0,
            fees_quote: 0,
            reserve_count: 0,
            created_ts: 0,
            last_deposit_ts: 0,
        }
    }

    pub fn write(&self, buf: &mut [u8]) -> Result<usize> {
        let mut w = Writer::new(buf);
        w.u8(self.version)?;
        w.u8(self.bump)?;
        w.u8(self.status)?;
        w.u8(self.reserved)?;
        w.fixed(&self.authority)?;
        w.fixed(&self.quote_mint)?;
        w.fixed(&self.share_mint)?;
        w.fixed(&self.quote_vault)?;
        w.u64(self.total_shares)?;
        w.u64(self.nav_quote)?;
        w.u64(self.fees_quote)?;
        w.u32(self.reserve_count)?;
        w.i64(self.created_ts)?;
        w.i64(self.last_deposit_ts)?;
        Ok(w.position())
    }

    pub fn read(bytes: &[u8]) -> Result<Self> {
        let mut r = Reader::new(bytes);
        let out = Self {
            version: r.u8()?,
            bump: r.u8()?,
            status: r.u8()?,
            reserved: r.u8()?,
            authority: r.fixed()?,
            quote_mint: r.fixed()?,
            share_mint: r.fixed()?,
            quote_vault: r.fixed()?,
            total_shares: r.u64()?,
            nav_quote: r.u64()?,
            fees_quote: r.u64()?,
            reserve_count: r.u32()?,
            created_ts: r.i64()?,
            last_deposit_ts: r.i64()?,
        };
        if out.version != BRAND_VERSION {
            return Err(Error::InvalidAccount);
        }
        Ok(out)
    }
}
