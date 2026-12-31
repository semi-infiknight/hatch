pub const SEED_RESERVE: &[u8] = b"reserve";
pub const SEED_TICKET: &[u8] = b"ticket";
pub const SEED_BRAND: &[u8] = b"brand";
pub const SEED_QUOTE_VAULT: &[u8] = b"quote_vault";
pub const SEED_BASE_VAULT: &[u8] = b"base_vault";
pub const SEED_SHARE_VAULT: &[u8] = b"share_vault";

pub const ITEM_SCALE: u64 = 1_000_000;
pub const USD_SCALE: u64 = 1_000_000;
pub const Q12: u128 = 1_000_000_000_000;
pub const BPS_DENOMINATOR: u32 = 10_000;

pub const RESERVE_VERSION: u8 = 1;
pub const TICKET_VERSION: u8 = 1;
pub const BRAND_VERSION: u8 = 1;

pub const STATUS_INIT: u8 = 0;
pub const STATUS_ACTIVE: u8 = 1;
pub const STATUS_PAUSED: u8 = 2;
pub const STATUS_WIND_DOWN: u8 = 3;

pub const TICKET_OPEN: u8 = 0;
pub const TICKET_FULFILLED: u8 = 1;
pub const TICKET_CANCELLED: u8 = 2;

pub const MAX_FEE_BPS: u16 = BPS_DENOMINATOR as u16;
pub const MAX_REDEEM_FEE_BPS: u16 = 1_000;
pub const MAX_ISSUE_PREMIUM_BPS: u16 = 5_000;
pub const MAX_RATIO_MOVE_BPS: u16 = 5_000;
pub const MAX_PRICE_DEVIATION_BPS: u16 = 3_000;
pub const MIN_SOLVENCY_BPS: u16 = 10_000;
pub const MAX_PRICE_AGE_SECS: i64 = 900;
pub const MAX_EPOCH_SECS: i64 = 86_400;

pub const ATTEST_DOMAIN: &[u8; 15] = b"HATCH_ATTEST_V1";

pub const ATTEST_KIND_PRICES: u8 = 1;
pub const ATTEST_KIND_INVENTORY: u8 = 2;
pub const ATTEST_KIND_BOTH: u8 = 3;
pub const ATTEST_KIND_DEPOSIT: u8 = 4;

pub const ATTEST_PAYLOAD_LEN: usize = 108;

pub const ED25519_PROGRAM_ID: [u8; 32] = [
    3, 125, 70, 214, 124, 147, 251, 190, 18, 249, 66, 143, 131, 141, 64, 255, 5, 112, 116, 73, 39,
    244, 138, 100, 252, 202, 112, 68, 128, 0, 0, 0,
];

pub const TOKEN_PROGRAM_ID: [u8; 32] = [
    6, 221, 246, 225, 215, 101, 161, 147, 217, 203, 225, 70, 206, 235, 121, 172, 28, 180, 133, 237,
    95, 91, 55, 145, 58, 140, 245, 133, 126, 255, 0, 169,
];

pub const TOKEN_2022_PROGRAM_ID: [u8; 32] = [
    6, 221, 246, 225, 238, 117, 143, 222, 24, 66, 93, 188, 228, 108, 205, 218, 182, 26, 252, 77,
    131, 185, 13, 39, 254, 189, 249, 40, 216, 161, 139, 252,
];

pub const DLMM_PROGRAM_ID: [u8; 32] = [
    4, 233, 225, 47, 188, 132, 232, 38, 201, 50, 204, 233, 226, 100, 12, 206, 21, 89, 12, 28, 98,
    115, 176, 146, 87, 8, 186, 59, 133, 32, 176, 188,
];
