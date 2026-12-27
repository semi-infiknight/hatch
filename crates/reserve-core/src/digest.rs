use crate::codec::{Reader, Writer};
use crate::constants::ATTEST_DOMAIN;
use crate::error::Result;

pub const PAYLOAD_LEN: usize = 15 + 32 + 1 + 8 * 5 + 4 + 8 + 8;

const _: () = assert!(PAYLOAD_LEN == crate::constants::ATTEST_PAYLOAD_LEN);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AttestPayload {
    pub reserve: [u8; 32],
    pub kind: u8,
    pub item_price_usd: u64,
    pub stock_price_usd: u64,
    pub inventory_delta_units: u64,
    pub clears_liability_units: u64,
    pub quote_delta: u64,
    pub epoch: u32,
    pub ts: i64,
    pub nonce: u64,
}

impl AttestPayload {
    pub fn encode(&self) -> [u8; PAYLOAD_LEN] {
        let mut buf = [0u8; PAYLOAD_LEN];
        let mut w = Writer::new(&mut buf);
        let _ = w.bytes(ATTEST_DOMAIN);
        let _ = w.fixed(&self.reserve);
        let _ = w.u8(self.kind);
        let _ = w.u64(self.item_price_usd);
        let _ = w.u64(self.stock_price_usd);
        let _ = w.u64(self.inventory_delta_units);
        let _ = w.u64(self.clears_liability_units);
        let _ = w.u64(self.quote_delta);
        let _ = w.u32(self.epoch);
        let _ = w.i64(self.ts);
        let _ = w.u64(self.nonce);
        buf
    }

    pub fn decode(bytes: &[u8]) -> Result<Self> {
        let mut r = Reader::new(bytes);
        let domain: [u8; 15] = r.fixed()?;
        if &domain != ATTEST_DOMAIN {
            return Err(crate::error::Error::InvalidSignature);
        }
        Ok(Self {
            reserve: r.fixed()?,
            kind: r.u8()?,
            item_price_usd: r.u64()?,
            stock_price_usd: r.u64()?,
            inventory_delta_units: r.u64()?,
            clears_liability_units: r.u64()?,
            quote_delta: r.u64()?,
            epoch: r.u32()?,
            ts: r.i64()?,
            nonce: r.u64()?,
        })
    }
}
