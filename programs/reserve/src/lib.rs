#![cfg_attr(not(feature = "host"), no_std)]

mod attest;
mod dlmm;
mod error;
mod instructions;
mod util;

use pinocchio::{
    entrypoint, error::ProgramError, nostd_panic_handler, AccountView, Address, ProgramResult,
};

entrypoint!(process_instruction);
nostd_panic_handler!();

pub const TAG_INIT_RESERVE: u8 = 0;
pub const TAG_INIT_BRAND: u8 = 1;
pub const TAG_SET_POOL: u8 = 2;
pub const TAG_ATTEST_PRICES: u8 = 3;
pub const TAG_ATTEST_INVENTORY: u8 = 4;
pub const TAG_DEPOSIT_ITEM: u8 = 5;
pub const TAG_ISSUE: u8 = 6;
pub const TAG_REDEEM: u8 = 7;
pub const TAG_CANCEL_TICKET: u8 = 8;
pub const TAG_FULFILL_TICKET: u8 = 9;
pub const TAG_CLAIM_FEES: u8 = 10;
pub const TAG_ROUTE_FEES: u8 = 11;
pub const TAG_REFRESH_NAV: u8 = 12;
pub const TAG_SET_STATUS: u8 = 13;
pub const TAG_UPDATE_PARAMS: u8 = 14;
pub const TAG_SET_ROLES: u8 = 15;
pub const TAG_ADD_LIQUIDITY: u8 = 16;
pub const TAG_REMOVE_LIQUIDITY: u8 = 17;

pub fn process_instruction(
    program_id: &Address,
    accounts: &mut [AccountView],
    data: &[u8],
) -> ProgramResult {
    let (tag, rest) = data
        .split_first()
        .ok_or(ProgramError::InvalidInstructionData)?;
    match *tag {
        TAG_INIT_RESERVE => instructions::init_reserve(program_id, accounts, rest),
        TAG_INIT_BRAND => instructions::init_brand_vault(program_id, accounts, rest),
        TAG_SET_POOL => instructions::set_pool(program_id, accounts, rest),
        TAG_ATTEST_PRICES => instructions::attest_prices(program_id, accounts, rest),
        TAG_ATTEST_INVENTORY => instructions::attest_inventory(program_id, accounts, rest),
        TAG_DEPOSIT_ITEM => instructions::deposit_item(program_id, accounts, rest),
        TAG_ISSUE => instructions::issue(program_id, accounts, rest),
        TAG_REDEEM => instructions::redeem(program_id, accounts, rest),
        TAG_CANCEL_TICKET => instructions::cancel_ticket(program_id, accounts, rest),
        TAG_FULFILL_TICKET => instructions::fulfill_ticket(program_id, accounts, rest),
        TAG_CLAIM_FEES => instructions::claim_fees(program_id, accounts, rest),
        TAG_ROUTE_FEES => instructions::route_fees(program_id, accounts, rest),
        TAG_REFRESH_NAV => instructions::refresh_nav(program_id, accounts, rest),
        TAG_SET_STATUS => instructions::set_status(program_id, accounts, rest),
        TAG_UPDATE_PARAMS => instructions::update_params(program_id, accounts, rest),
        TAG_SET_ROLES => instructions::set_roles(program_id, accounts, rest),
        TAG_ADD_LIQUIDITY => instructions::add_liquidity(program_id, accounts, rest),
        TAG_REMOVE_LIQUIDITY => instructions::remove_liquidity(program_id, accounts, rest),
        _ => Err(ProgramError::InvalidInstructionData),
    }
}
