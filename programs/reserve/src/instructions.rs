use pinocchio::{
    cpi::{Seed, Signer},
    error::ProgramError,
    sysvars::{clock::Clock, Sysvar},
    AccountView, Address, ProgramResult,
};
use reserve_core::{
    constants::*,
    digest::AttestPayload,
    fixed::to_u64,
    math::{
        free_units, item_price_quote, nav_total_q12, redemption_tokens, tokens_for_units,
        units_for_quote,
    },
    policy::{
        ensure_backed, ensure_mint_cap, ensure_premium, ensure_price_age, ensure_price_deviation,
        ensure_redeem_cap, ensure_redeemable, next_ratio, split_fees,
    },
    state::{BrandVault, Reserve, Ticket},
    Params,
};

use crate::{
    attest,
    dlmm::{self, LiquidityArgs},
    error::to_program_error,
    util::*,
};

fn read_u8(data: &[u8], offset: usize) -> Result<u8, ProgramError> {
    data.get(offset)
        .copied()
        .ok_or(ProgramError::InvalidInstructionData)
}

fn read_u16(data: &[u8], offset: usize) -> Result<u16, ProgramError> {
    let slice = data
        .get(offset..offset + 2)
        .ok_or(ProgramError::InvalidInstructionData)?;
    Ok(u16::from_le_bytes([slice[0], slice[1]]))
}

fn read_u32(data: &[u8], offset: usize) -> Result<u32, ProgramError> {
    let slice = data
        .get(offset..offset + 4)
        .ok_or(ProgramError::InvalidInstructionData)?;
    Ok(u32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]))
}

fn read_i32(data: &[u8], offset: usize) -> Result<i32, ProgramError> {
    Ok(read_u32(data, offset)? as i32)
}

fn read_i64(data: &[u8], offset: usize) -> Result<i64, ProgramError> {
    Ok(read_u64(data, offset)? as i64)
}

fn read_params(data: &[u8], offset: usize) -> Result<Params, ProgramError> {
    let mut cursor = offset;
    let redeem_fee_bps = read_u16(data, cursor)?;
    cursor += 2;
    let issue_premium_bps = read_u16(data, cursor)?;
    cursor += 2;
    let max_ratio_move_bps = read_u16(data, cursor)?;
    cursor += 2;
    let sku_fee_bps = read_u16(data, cursor)?;
    cursor += 2;
    let brand_fee_bps = read_u16(data, cursor)?;
    cursor += 2;
    let ops_fee_bps = read_u16(data, cursor)?;
    cursor += 2;
    let max_price_deviation_bps = read_u16(data, cursor)?;
    cursor += 2;
    let ratio_min = read_u64(data, cursor)?;
    cursor += 8;
    let ratio_max = read_u64(data, cursor)?;
    cursor += 8;
    let mint_cap_quote = read_u64(data, cursor)?;
    cursor += 8;
    let redeem_cap_units = read_u64(data, cursor)?;
    cursor += 8;
    let epoch_secs = read_i64(data, cursor)?;
    cursor += 8;
    let max_price_age_secs = read_i64(data, cursor)?;
    cursor += 8;
    let redemption_sla_secs = read_i64(data, cursor)?;
    Ok(Params {
        redeem_fee_bps,
        issue_premium_bps,
        max_ratio_move_bps,
        sku_fee_bps,
        brand_fee_bps,
        ops_fee_bps,
        ratio_min,
        ratio_max,
        mint_cap_quote,
        redeem_cap_units,
        epoch_secs,
        max_price_age_secs,
        max_price_deviation_bps,
        redemption_sla_secs,
    })
}

fn epoch_roll(reserve: &mut Reserve, now: i64) {
    if reserve.epoch_start_ts == 0 {
        reserve.epoch_start_ts = now;
        return;
    }
    let elapsed = now.saturating_sub(reserve.epoch_start_ts);
    if elapsed < reserve.params.epoch_secs {
        return;
    }
    let periods = (elapsed / reserve.params.epoch_secs) as u32;
    reserve.epoch = reserve.epoch.saturating_add(periods);
    reserve.epoch_start_ts += (periods as i64) * reserve.params.epoch_secs;
    reserve.epoch_minted_quote = 0;
    reserve.epoch_redeemed_units = 0;
}

fn item_price(reserve: &Reserve) -> Result<u64, ProgramError> {
    item_price_quote(reserve.item_price_usd, reserve.stock_price_usd).map_err(to_program_error)
}

fn recompute_nav(reserve: &mut Reserve, quote_assets: u64, now: i64) -> ProgramResult {
    epoch_roll(reserve, now);
    if reserve.supply == 0 || reserve.item_price_usd == 0 || reserve.stock_price_usd == 0 {
        reserve.nav_quote_q12 = 0;
        return Ok(());
    }
    let price = item_price(reserve)?;
    let free = free_units(reserve.inventory_units, reserve.claims_units);
    let nav = nav_total_q12(free, price, quote_assets, reserve.supply).map_err(to_program_error)?;
    reserve.nav_quote_q12 = to_u64(nav).map_err(to_program_error)?;
    if free > 0 {
        let moved = next_ratio(
            reserve.tokens_per_item,
            reserve.supply,
            free,
            reserve.params.max_ratio_move_bps,
            reserve.params.ratio_min,
            reserve.params.ratio_max,
        )
        .map_err(to_program_error)?;
        reserve.tokens_per_item = moved.ratio;
    }
    Ok(())
}

fn require_supply_sync(reserve: &Reserve, base_mint: &AccountView) -> ProgramResult {
    let mint = mint_info(base_mint)?;
    if mint.supply != reserve.supply {
        return Err(to_program_error(reserve_core::Error::InvalidAccount));
    }
    Ok(())
}

fn require_active(reserve: &Reserve) -> ProgramResult {
    if !reserve.is_active() {
        return Err(to_program_error(reserve_core::Error::InvalidStatus));
    }
    Ok(())
}

fn require_authority(reserve: &Reserve, signer: &AccountView) -> ProgramResult {
    require_signer(signer)?;
    require_key(signer, &reserve.authority)
}

pub fn init_reserve(
    program_id: &Address,
    accounts: &mut [AccountView],
    data: &[u8],
) -> ProgramResult {
    let payer = account_at(accounts, 0)?;
    let reserve_account = account_at(accounts, 1)?;
    let quote_mint = account_at(accounts, 2)?;
    let base_mint = account_at(accounts, 3)?;
    let brand_account = account_at(accounts, 4)?;
    require_signer(payer)?;

    let quote_decimals = read_u8(data, 0)?;
    let base_decimals = read_u8(data, 1)?;
    let mut sku_hash = [0u8; 32];
    sku_hash.copy_from_slice(
        data.get(2..34)
            .ok_or(ProgramError::InvalidInstructionData)?,
    );
    let ratio = read_u64(data, 34)?;
    let params = read_params(data, 42)?;
    params.validate().map_err(to_program_error)?;

    let base_mint_key = *base_mint.address().as_array();
    let quote_mint_key = *quote_mint.address().as_array();

    require_pda(
        &[SEED_RESERVE, base_mint_key.as_slice()],
        reserve_account,
        program_id,
    )?;
    if !reserve_account.owned_by(program_id) {
        return Err(ProgramError::IncorrectProgramId);
    }

    let base_mint_data = mint_info(base_mint)?;
    let quote_mint_data = mint_info(quote_mint)?;
    if base_mint_data.supply != 0 {
        return Err(to_program_error(reserve_core::Error::InvalidParam));
    }
    if quote_mint_data.decimals != quote_decimals || base_mint_data.decimals != base_decimals {
        return Err(to_program_error(reserve_core::Error::InvalidParam));
    }
    match base_mint_data.authority {
        Some(authority) if &authority == reserve_account.address().as_array() => {}
        _ => return Err(ProgramError::IncorrectAuthority),
    }

    let brand = load_brand(brand_account, program_id)?;
    if brand.quote_mint != quote_mint_key {
        return Err(to_program_error(reserve_core::Error::InvalidAccount));
    }

    let mut reserve = Reserve::new(
        reserve_account.address().as_array()[31],
        quote_decimals,
        base_decimals,
        quote_mint_key,
        base_mint_key,
        sku_hash,
        *payer.address().as_array(),
        params,
    );
    let bump = require_pda(
        &[SEED_RESERVE, base_mint_key.as_slice()],
        reserve_account,
        program_id,
    )?;
    reserve.bump = bump;
    reserve.brand_vault = *brand_account.address().as_array();
    reserve.tokens_per_item = ratio.max(1);
    reserve.epoch_start_ts = Clock::get()?.unix_timestamp;
    reserve.status = STATUS_INIT;

    store_reserve(account_at_mut(accounts, 1)?, &reserve)?;
    Ok(())
}

pub fn init_brand_vault(
    program_id: &Address,
    accounts: &mut [AccountView],
    _data: &[u8],
) -> ProgramResult {
    let payer = account_at(accounts, 0)?;
    let brand_account = account_at(accounts, 1)?;
    let quote_mint = account_at(accounts, 2)?;
    let share_mint = account_at(accounts, 3)?;
    let quote_vault = account_at(accounts, 4)?;
    require_signer(payer)?;

    let quote_mint_key = *quote_mint.address().as_array();
    let bump = require_pda(
        &[SEED_BRAND, quote_mint_key.as_slice()],
        brand_account,
        program_id,
    )?;
    if !brand_account.owned_by(program_id) {
        return Err(ProgramError::IncorrectProgramId);
    }
    let vault = token_info(quote_vault)?;
    if vault.mint != quote_mint_key || &vault.owner != brand_account.address().as_array() {
        return Err(to_program_error(reserve_core::Error::InvalidAccount));
    }
    match mint_info(share_mint)?.authority {
        Some(authority) if &authority == brand_account.address().as_array() => {}
        _ => return Err(ProgramError::IncorrectAuthority),
    }

    let mut brand = BrandVault::new(
        bump,
        *payer.address().as_array(),
        quote_mint_key,
        *share_mint.address().as_array(),
    );
    brand.quote_vault = *quote_vault.address().as_array();
    brand.created_ts = Clock::get()?.unix_timestamp;
    store_brand(account_at_mut(accounts, 1)?, &brand)?;
    Ok(())
}

pub fn set_pool(program_id: &Address, accounts: &mut [AccountView], _data: &[u8]) -> ProgramResult {
    let authority = account_at(accounts, 0)?;
    let reserve_account = account_at(accounts, 1)?;
    let lb_pair = account_at(accounts, 2)?;
    let position = account_at(accounts, 3)?;
    let quote_vault = account_at(accounts, 4)?;
    let base_vault = account_at(accounts, 5)?;
    let dlmm_program = account_at(accounts, 8)?;

    let mut reserve = load_reserve(reserve_account, program_id)?;
    require_authority(&reserve, authority)?;
    require_key(dlmm_program, &DLMM_PROGRAM_ID)?;

    let quote = token_info(quote_vault)?;
    let base = token_info(base_vault)?;
    if quote.mint != reserve.quote_mint || base.mint != reserve.base_mint {
        return Err(to_program_error(reserve_core::Error::InvalidAccount));
    }
    if &quote.owner != reserve_account.address().as_array()
        || &base.owner != reserve_account.address().as_array()
    {
        return Err(to_program_error(reserve_core::Error::InvalidAccount));
    }

    reserve.lb_pair = *lb_pair.address().as_array();
    reserve.position = *position.address().as_array();
    reserve.quote_vault = *quote_vault.address().as_array();
    reserve.base_vault = *base_vault.address().as_array();
    reserve.status = STATUS_ACTIVE;
    if reserve.epoch_start_ts == 0 {
        reserve.epoch_start_ts = Clock::get()?.unix_timestamp;
    }
    store_reserve(account_at_mut(accounts, 1)?, &reserve)?;
    Ok(())
}

fn apply_attestation(
    program_id: &Address,
    accounts: &mut [AccountView],
    data: &[u8],
    allowed: &[u8],
) -> Result<AttestPayload, ProgramError> {
    let reserve_account = account_at(accounts, 0)?;
    let instructions_sysvar = account_at(accounts, 1)?;
    let mut reserve = load_reserve(reserve_account, program_id)?;

    if data.len() != ATTEST_PAYLOAD_LEN + 64 {
        return Err(ProgramError::InvalidInstructionData);
    }
    let payload_bytes = &data[..ATTEST_PAYLOAD_LEN];
    let signature = &data[ATTEST_PAYLOAD_LEN..];
    let payload = attest::verify(
        instructions_sysvar,
        payload_bytes,
        signature,
        &reserve.attestor,
    )?;

    if &payload.reserve != reserve_account.address().as_array() {
        return Err(to_program_error(reserve_core::Error::InvalidSignature));
    }
    if !allowed.contains(&payload.kind) {
        return Err(to_program_error(reserve_core::Error::InvalidSignature));
    }
    let now = Clock::get()?.unix_timestamp;
    if payload.ts < reserve.prices_ts {
        return Err(to_program_error(reserve_core::Error::StaleOracle));
    }

    if payload.kind == ATTEST_KIND_PRICES || payload.kind == ATTEST_KIND_BOTH {
        ensure_price_deviation(
            reserve.item_price_usd,
            payload.item_price_usd,
            reserve.params.max_price_deviation_bps,
        )
        .map_err(to_program_error)?;
        ensure_price_deviation(
            reserve.stock_price_usd,
            payload.stock_price_usd,
            reserve.params.max_price_deviation_bps,
        )
        .map_err(to_program_error)?;
        reserve.item_price_usd = payload.item_price_usd;
        reserve.stock_price_usd = payload.stock_price_usd;
        reserve.prices_ts = payload.ts;
        reserve.prices_seq = reserve.prices_seq.saturating_add(1);
    }

    if payload.kind == ATTEST_KIND_INVENTORY
        || payload.kind == ATTEST_KIND_BOTH
        || payload.kind == ATTEST_KIND_DEPOSIT
    {
        if payload.clears_liability_units > payload.inventory_delta_units {
            return Err(to_program_error(reserve_core::Error::InvalidParam));
        }
        if payload.clears_liability_units > reserve.liability_units {
            return Err(to_program_error(reserve_core::Error::InvalidParam));
        }
        reserve.inventory_units = reserve
            .inventory_units
            .checked_add(payload.inventory_delta_units)
            .ok_or(ProgramError::ArithmeticOverflow)?;
        reserve.liability_units -= payload.clears_liability_units;
    }

    let quote_assets = match accounts.len() {
        n if n > 2 => token_amount(account_at(accounts, 2)?)?,
        _ => 0,
    };
    recompute_nav(&mut reserve, quote_assets, now)?;
    if reserve.supply > 0 {
        let free = free_units(reserve.inventory_units, reserve.claims_units);
        ensure_backed(free, reserve.supply, reserve.tokens_per_item).map_err(to_program_error)?;
    }
    store_reserve(account_at_mut(accounts, 0)?, &reserve)?;
    Ok(payload)
}

pub fn attest_prices(
    program_id: &Address,
    accounts: &mut [AccountView],
    data: &[u8],
) -> ProgramResult {
    apply_attestation(
        program_id,
        accounts,
        data,
        &[ATTEST_KIND_PRICES, ATTEST_KIND_BOTH],
    )?;
    Ok(())
}

pub fn attest_inventory(
    program_id: &Address,
    accounts: &mut [AccountView],
    data: &[u8],
) -> ProgramResult {
    apply_attestation(
        program_id,
        accounts,
        data,
        &[ATTEST_KIND_INVENTORY, ATTEST_KIND_BOTH],
    )?;
    Ok(())
}

pub fn deposit_item(
    program_id: &Address,
    accounts: &mut [AccountView],
    data: &[u8],
) -> ProgramResult {
    let depositor = account_at(accounts, 0)?;
    let reserve_account = account_at(accounts, 1)?;
    let instructions_sysvar = account_at(accounts, 2)?;
    let base_mint = account_at(accounts, 3)?;
    let depositor_base = account_at(accounts, 4)?;
    let token_program = account_at(accounts, 5)?;
    let quote_vault = account_at(accounts, 6)?;
    require_signer(depositor)?;
    require_token_program(token_program)?;

    let mut reserve = load_reserve(reserve_account, program_id)?;
    require_active(&reserve)?;
    require_key(base_mint, &reserve.base_mint)?;
    if data.len() != ATTEST_PAYLOAD_LEN + 64 {
        return Err(ProgramError::InvalidInstructionData);
    }
    let payload = attest::verify(
        instructions_sysvar,
        &data[..ATTEST_PAYLOAD_LEN],
        &data[ATTEST_PAYLOAD_LEN..],
        &reserve.attestor,
    )?;
    if payload.kind != ATTEST_KIND_DEPOSIT
        || &payload.reserve != reserve_account.address().as_array()
        || payload.inventory_delta_units == 0
    {
        return Err(to_program_error(reserve_core::Error::InvalidSignature));
    }
    let deposited = token_info(depositor_base)?;
    if deposited.mint != reserve.base_mint {
        return Err(to_program_error(reserve_core::Error::InvalidAccount));
    }
    require_supply_sync(&reserve, base_mint)?;

    let minted = tokens_for_units(payload.inventory_delta_units, reserve.tokens_per_item)
        .map_err(to_program_error)?;
    reserve.inventory_units = reserve
        .inventory_units
        .checked_add(payload.inventory_delta_units)
        .ok_or(ProgramError::ArithmeticOverflow)?;
    reserve.supply = reserve
        .supply
        .checked_add(minted)
        .ok_or(ProgramError::ArithmeticOverflow)?;
    let free = free_units(reserve.inventory_units, reserve.claims_units);
    ensure_backed(free, reserve.supply, reserve.tokens_per_item).map_err(to_program_error)?;

    let bump = [reserve.bump];
    let seed_slices: [&[u8]; 3] = [SEED_RESERVE, reserve.base_mint.as_slice(), &bump];
    let seed_objects = [
        Seed::from(seed_slices[0]),
        Seed::from(seed_slices[1]),
        Seed::from(seed_slices[2]),
    ];
    let signer_seeds = [Signer::from(&seed_objects)];
    mint_to(
        token_program,
        base_mint,
        depositor_base,
        reserve_account,
        minted,
        &signer_seeds,
    )?;

    let now = Clock::get()?.unix_timestamp;
    let quote_assets = token_amount(quote_vault)?;
    reserve.prices_ts = reserve.prices_ts.max(payload.ts);
    recompute_nav(&mut reserve, quote_assets, now)?;
    store_reserve(account_at_mut(accounts, 1)?, &reserve)?;
    Ok(())
}

pub fn issue(program_id: &Address, accounts: &mut [AccountView], data: &[u8]) -> ProgramResult {
    let buyer = account_at(accounts, 0)?;
    let reserve_account = account_at(accounts, 1)?;
    let quote_mint = account_at(accounts, 2)?;
    let buyer_quote = account_at(accounts, 3)?;
    let base_mint = account_at(accounts, 4)?;
    let buyer_base = account_at(accounts, 5)?;
    let quote_vault = account_at(accounts, 6)?;
    let token_program = account_at(accounts, 7)?;
    require_signer(buyer)?;
    require_token_program(token_program)?;

    let quote_in = read_u64(data, 0)?;
    if quote_in == 0 {
        return Err(to_program_error(reserve_core::Error::ZeroAmount));
    }

    let mut reserve = load_reserve(reserve_account, program_id)?;
    require_active(&reserve)?;
    require_key(quote_mint, &reserve.quote_mint)?;
    require_key(base_mint, &reserve.base_mint)?;
    if reserve.supply == 0 {
        return Err(to_program_error(reserve_core::Error::InvalidStatus));
    }

    require_supply_sync(&reserve, base_mint)?;

    let now = Clock::get()?.unix_timestamp;
    ensure_price_age(now, reserve.prices_ts, reserve.params.max_price_age_secs)
        .map_err(to_program_error)?;
    ensure_mint_cap(
        reserve.params.mint_cap_quote,
        reserve.epoch_minted_quote,
        quote_in,
    )
    .map_err(to_program_error)?;

    let price = item_price(&reserve)?;
    let free = free_units(reserve.inventory_units, reserve.claims_units);
    let quote_assets = token_amount(quote_vault)?;
    let nav = if reserve.supply == 0 {
        0u128
    } else {
        nav_total_q12(free, price, quote_assets, reserve.supply).map_err(to_program_error)?
    };
    let band = reserve_core::math::band(
        nav,
        reserve.params.redeem_fee_bps,
        reserve.params.issue_premium_bps,
    )
    .map_err(to_program_error)?;

    let tokens_out = to_u64(
        reserve_core::fixed::mul_div_floor(quote_in as u128, Q12, band.cap_q12.max(1))
            .map_err(to_program_error)?,
    )
    .map_err(to_program_error)?;
    if tokens_out == 0 {
        return Err(to_program_error(reserve_core::Error::ZeroAmount));
    }
    if nav > 0 {
        ensure_premium(nav, quote_in, tokens_out, reserve.params.issue_premium_bps)
            .map_err(to_program_error)?;
    }
    let units = units_for_quote(quote_in, price).map_err(to_program_error)?;

    let purchased = token_info(buyer_quote)?;
    if purchased.mint != reserve.quote_mint {
        return Err(to_program_error(reserve_core::Error::InvalidAccount));
    }

    transfer_tokens(
        token_program,
        buyer_quote,
        quote_vault,
        buyer,
        quote_in,
        &[],
    )?;

    let bump = [reserve.bump];
    let seed_slices: [&[u8]; 3] = [SEED_RESERVE, reserve.base_mint.as_slice(), &bump];
    let seed_objects = [
        Seed::from(seed_slices[0]),
        Seed::from(seed_slices[1]),
        Seed::from(seed_slices[2]),
    ];
    let signer_seeds = [Signer::from(&seed_objects)];
    mint_to(
        token_program,
        base_mint,
        buyer_base,
        reserve_account,
        tokens_out,
        &signer_seeds,
    )?;

    reserve.supply = reserve
        .supply
        .checked_add(tokens_out)
        .ok_or(ProgramError::ArithmeticOverflow)?;
    reserve.liability_units = reserve
        .liability_units
        .checked_add(units)
        .ok_or(ProgramError::ArithmeticOverflow)?;
    reserve.epoch_minted_quote = reserve
        .epoch_minted_quote
        .checked_add(quote_in)
        .ok_or(ProgramError::ArithmeticOverflow)?;
    let assets_after = token_amount(quote_vault)?;
    recompute_nav(&mut reserve, assets_after, now)?;
    store_reserve(account_at_mut(accounts, 1)?, &reserve)?;
    Ok(())
}

pub fn redeem(program_id: &Address, accounts: &mut [AccountView], data: &[u8]) -> ProgramResult {
    let owner = account_at(accounts, 0)?;
    let reserve_account = account_at(accounts, 1)?;
    let base_mint = account_at(accounts, 2)?;
    let owner_base = account_at(accounts, 3)?;
    let ticket_account = account_at(accounts, 4)?;
    let token_program = account_at(accounts, 5)?;
    require_signer(owner)?;
    require_token_program(token_program)?;

    let units = read_u64(data, 0)?;
    if units == 0 {
        return Err(to_program_error(reserve_core::Error::ZeroAmount));
    }

    let mut reserve = load_reserve(reserve_account, program_id)?;
    require_active(&reserve)?;
    require_key(base_mint, &reserve.base_mint)?;
    require_supply_sync(&reserve, base_mint)?;
    let now = Clock::get()?.unix_timestamp;
    ensure_price_age(now, reserve.prices_ts, reserve.params.max_price_age_secs)
        .map_err(to_program_error)?;
    ensure_redeemable(reserve.inventory_units, reserve.claims_units, units)
        .map_err(to_program_error)?;
    ensure_redeem_cap(
        reserve.params.redeem_cap_units,
        reserve.epoch_redeemed_units,
        units,
    )
    .map_err(to_program_error)?;

    let tokens = redemption_tokens(
        units,
        reserve.tokens_per_item,
        reserve.params.redeem_fee_bps,
    )
    .map_err(to_program_error)?;
    if tokens == 0 {
        return Err(to_program_error(reserve_core::Error::ZeroAmount));
    }

    let nonce = reserve
        .tickets_opened
        .checked_add(1)
        .ok_or(ProgramError::ArithmeticOverflow)?;
    let nonce_bytes = nonce.to_le_bytes();
    let bump = require_pda(
        &[
            SEED_TICKET,
            reserve_account.address().as_array().as_slice(),
            nonce_bytes.as_slice(),
        ],
        ticket_account,
        program_id,
    )?;
    if !ticket_account.owned_by(program_id) {
        return Err(ProgramError::IncorrectProgramId);
    }
    {
        let data = ticket_account.try_borrow()?;
        if data.first().copied().unwrap_or(0) != 0 {
            return Err(ProgramError::AccountAlreadyInitialized);
        }
    }

    burn_tokens(token_program, owner_base, base_mint, owner, tokens, &[])?;

    reserve.supply = reserve
        .supply
        .checked_sub(tokens)
        .ok_or(ProgramError::ArithmeticOverflow)?;
    reserve.claims_units = reserve
        .claims_units
        .checked_add(units)
        .ok_or(ProgramError::ArithmeticOverflow)?;
    reserve.tickets_opened = nonce;
    reserve.epoch_redeemed_units = reserve
        .epoch_redeemed_units
        .checked_add(units)
        .ok_or(ProgramError::ArithmeticOverflow)?;
    reserve.redeemed_units_total = reserve
        .redeemed_units_total
        .checked_add(units)
        .ok_or(ProgramError::ArithmeticOverflow)?;

    let price = item_price(&reserve)?;
    let ticket = Ticket::new(
        bump,
        *reserve_account.address().as_array(),
        *owner.address().as_array(),
        units,
        tokens,
        price,
        nonce,
        now,
        now + reserve.params.redemption_sla_secs,
    );
    let quote_assets = token_amount(account_at(accounts, 6)?)?;
    recompute_nav(&mut reserve, quote_assets, now)?;
    store_ticket(account_at_mut(accounts, 4)?, &ticket)?;
    store_reserve(account_at_mut(accounts, 1)?, &reserve)?;
    Ok(())
}

pub fn cancel_ticket(
    program_id: &Address,
    accounts: &mut [AccountView],
    _data: &[u8],
) -> ProgramResult {
    let owner = account_at(accounts, 0)?;
    let reserve_account = account_at(accounts, 1)?;
    let ticket_account = account_at(accounts, 2)?;
    let base_mint = account_at(accounts, 3)?;
    let owner_base = account_at(accounts, 4)?;
    let token_program = account_at(accounts, 5)?;
    let quote_vault = account_at(accounts, 6)?;
    require_signer(owner)?;
    require_token_program(token_program)?;

    let mut ticket = load_ticket(ticket_account, program_id)?;
    let mut reserve = load_reserve(reserve_account, program_id)?;
    if &ticket.reserve != reserve_account.address().as_array()
        || &ticket.owner != owner.address().as_array()
    {
        return Err(to_program_error(reserve_core::Error::Unauthorized));
    }
    if !ticket.is_open() {
        return Err(to_program_error(reserve_core::Error::TicketNotOpen));
    }
    require_key(base_mint, &reserve.base_mint)?;

    let bump = [reserve.bump];
    let seed_slices: [&[u8]; 3] = [SEED_RESERVE, reserve.base_mint.as_slice(), &bump];
    let seed_objects = [
        Seed::from(seed_slices[0]),
        Seed::from(seed_slices[1]),
        Seed::from(seed_slices[2]),
    ];
    let signer_seeds = [Signer::from(&seed_objects)];
    mint_to(
        token_program,
        base_mint,
        owner_base,
        reserve_account,
        ticket.tokens_burned,
        &signer_seeds,
    )?;

    reserve.supply = reserve
        .supply
        .checked_add(ticket.tokens_burned)
        .ok_or(ProgramError::ArithmeticOverflow)?;
    reserve.claims_units = reserve
        .claims_units
        .checked_sub(ticket.units)
        .ok_or(ProgramError::ArithmeticOverflow)?;
    ticket.status = TICKET_CANCELLED;

    let now = Clock::get()?.unix_timestamp;
    let quote_assets = token_amount(quote_vault)?;
    recompute_nav(&mut reserve, quote_assets, now)?;
    store_ticket(account_at_mut(accounts, 2)?, &ticket)?;
    store_reserve(account_at_mut(accounts, 1)?, &reserve)?;
    Ok(())
}

pub fn fulfill_ticket(
    program_id: &Address,
    accounts: &mut [AccountView],
    data: &[u8],
) -> ProgramResult {
    let fulfillment = account_at(accounts, 0)?;
    let reserve_account = account_at(accounts, 1)?;
    let ticket_account = account_at(accounts, 2)?;
    let quote_vault = account_at(accounts, 3)?;

    let mut reserve = load_reserve(reserve_account, program_id)?;
    require_signer(fulfillment)?;
    if &reserve.fulfillment != fulfillment.address().as_array() {
        return Err(to_program_error(reserve_core::Error::Unauthorized));
    }

    let mut ticket = load_ticket(ticket_account, program_id)?;
    if &ticket.reserve != reserve_account.address().as_array() || !ticket.is_open() {
        return Err(to_program_error(reserve_core::Error::TicketNotOpen));
    }

    let mut carrier_hash = [0u8; 32];
    carrier_hash.copy_from_slice(
        data.get(0..32)
            .ok_or(ProgramError::InvalidInstructionData)?,
    );

    let now = Clock::get()?.unix_timestamp;
    ticket.status = TICKET_FULFILLED;
    ticket.fulfilled_ts = now;
    ticket.carrier_hash = carrier_hash;

    reserve.claims_units = reserve
        .claims_units
        .checked_sub(ticket.units)
        .ok_or(ProgramError::ArithmeticOverflow)?;
    reserve.inventory_units = reserve
        .inventory_units
        .checked_sub(ticket.units)
        .ok_or(ProgramError::ArithmeticOverflow)?;

    let quote_assets = token_amount(quote_vault)?;
    recompute_nav(&mut reserve, quote_assets, now)?;
    store_ticket(account_at_mut(accounts, 2)?, &ticket)?;
    store_reserve(account_at_mut(accounts, 1)?, &reserve)?;
    Ok(())
}

pub fn claim_fees(
    program_id: &Address,
    accounts: &mut [AccountView],
    data: &[u8],
) -> ProgramResult {
    let authority = account_at(accounts, 0)?;
    let reserve_account = account_at(accounts, 1)?;
    let dlmm_program = account_at(accounts, 14)?;
    let mut reserve = load_reserve(reserve_account, program_id)?;
    require_authority(&reserve, authority)?;
    require_key(dlmm_program, &DLMM_PROGRAM_ID)?;
    require_key(account_at(accounts, 2)?, &reserve.lb_pair)?;
    require_key(account_at(accounts, 3)?, &reserve.position)?;

    let min_bin_id = read_i32(data, 0)?;
    let max_bin_id = read_i32(data, 4)?;
    if min_bin_id > max_bin_id {
        return Err(to_program_error(reserve_core::Error::InvalidParam));
    }
    let slice_count = read_u8(data, 8)? as usize;
    let mut slices = [(0u8, 0u8); 8];
    if slice_count > slices.len() {
        return Err(ProgramError::InvalidInstructionData);
    }
    for (index, slot) in slices.iter_mut().take(slice_count).enumerate() {
        let offset = 9 + index * 2;
        *slot = (read_u8(data, offset)?, read_u8(data, offset + 1)?);
    }

    let token_x = *account_at(accounts, 8)?.address().as_array();
    let token_y = *account_at(accounts, 9)?.address().as_array();
    let quote_is_x = if token_x == reserve.quote_mint && token_y == reserve.base_mint {
        true
    } else if token_y == reserve.quote_mint && token_x == reserve.base_mint {
        false
    } else {
        return Err(to_program_error(reserve_core::Error::InvalidAccount));
    };

    let user_token_x_account = account_at(accounts, 6)?;
    let user_token_y_account = account_at(accounts, 7)?;

    let quote_before = if quote_is_x {
        token_amount(user_token_x_account)?
    } else {
        token_amount(user_token_y_account)?
    };
    let base_before = if quote_is_x {
        token_amount(user_token_y_account)?
    } else {
        token_amount(user_token_x_account)?
    };

    let bump = [reserve.bump];
    let seed_slices: [&[u8]; 3] = [SEED_RESERVE, reserve.base_mint.as_slice(), &bump];
    let seed_objects = [
        Seed::from(seed_slices[0]),
        Seed::from(seed_slices[1]),
        Seed::from(seed_slices[2]),
    ];
    let signer_seeds = [Signer::from(&seed_objects)];
    let remaining = accounts
        .get(15..)
        .ok_or(ProgramError::NotEnoughAccountKeys)?;
    dlmm::claim_fee2(
        dlmm_program,
        account_at(accounts, 2)?,
        account_at(accounts, 3)?,
        reserve_account,
        account_at(accounts, 4)?,
        account_at(accounts, 5)?,
        user_token_x_account,
        user_token_y_account,
        account_at(accounts, 8)?,
        account_at(accounts, 9)?,
        account_at(accounts, 10)?,
        account_at(accounts, 11)?,
        account_at(accounts, 12)?,
        account_at(accounts, 13)?,
        remaining,
        &slices[..slice_count],
        min_bin_id,
        max_bin_id,
        &signer_seeds,
    )?;

    let quote_after = if quote_is_x {
        token_amount(account_at(accounts, 6)?)?
    } else {
        token_amount(account_at(accounts, 7)?)?
    };
    let base_after = if quote_is_x {
        token_amount(account_at(accounts, 7)?)?
    } else {
        token_amount(account_at(accounts, 6)?)?
    };

    reserve.fees_quote_accrued = reserve
        .fees_quote_accrued
        .checked_add(quote_after.saturating_sub(quote_before))
        .ok_or(ProgramError::ArithmeticOverflow)?;
    reserve.fees_base_accrued = reserve
        .fees_base_accrued
        .checked_add(base_after.saturating_sub(base_before))
        .ok_or(ProgramError::ArithmeticOverflow)?;

    let now = Clock::get()?.unix_timestamp;
    recompute_nav(&mut reserve, quote_after, now)?;
    store_reserve(account_at_mut(accounts, 1)?, &reserve)?;
    Ok(())
}

pub fn route_fees(
    program_id: &Address,
    accounts: &mut [AccountView],
    data: &[u8],
) -> ProgramResult {
    let authority = account_at(accounts, 0)?;
    let reserve_account = account_at(accounts, 1)?;
    let quote_vault = account_at(accounts, 3)?;
    let brand_quote_vault = account_at(accounts, 4)?;
    let ops_vault = account_at(accounts, 5)?;
    let brand_account = account_at(accounts, 6)?;
    let token_program = account_at(accounts, 7)?;
    require_token_program(token_program)?;

    let mut reserve = load_reserve(reserve_account, program_id)?;
    require_authority(&reserve, authority)?;
    let amount = read_u64(data, 0)?;
    if amount == 0 || amount > reserve.fees_quote_accrued {
        return Err(to_program_error(reserve_core::Error::InvalidParam));
    }

    let split = split_fees(
        amount,
        reserve.params.sku_fee_bps,
        reserve.params.brand_fee_bps,
        reserve.params.ops_fee_bps,
    )
    .map_err(to_program_error)?;

    let brand_info = token_info(brand_quote_vault)?;
    if brand_info.mint != reserve.quote_mint {
        return Err(to_program_error(reserve_core::Error::InvalidAccount));
    }
    let ops_info = token_info(ops_vault)?;
    if ops_info.mint != reserve.quote_mint {
        return Err(to_program_error(reserve_core::Error::InvalidAccount));
    }

    if split.brand > 0 {
        transfer_tokens(
            token_program,
            quote_vault,
            brand_quote_vault,
            reserve_account,
            split.brand,
            &[],
        )?;
    }
    if split.ops > 0 {
        transfer_tokens(
            token_program,
            quote_vault,
            ops_vault,
            reserve_account,
            split.ops,
            &[],
        )?;
    }

    let mut brand = load_brand(brand_account, program_id)?;
    if brand.quote_mint != reserve.quote_mint {
        return Err(to_program_error(reserve_core::Error::InvalidAccount));
    }
    brand.fees_quote = brand
        .fees_quote
        .checked_add(split.brand)
        .ok_or(ProgramError::ArithmeticOverflow)?;
    brand.nav_quote = brand
        .nav_quote
        .checked_add(split.brand)
        .ok_or(ProgramError::ArithmeticOverflow)?;
    let now = Clock::get()?.unix_timestamp;
    brand.last_deposit_ts = now;

    reserve.fees_quote_accrued -= amount;
    reserve.fees_quote_routed_sku = reserve
        .fees_quote_routed_sku
        .checked_add(split.sku)
        .ok_or(ProgramError::ArithmeticOverflow)?;
    reserve.fees_quote_routed_brand = reserve
        .fees_quote_routed_brand
        .checked_add(split.brand)
        .ok_or(ProgramError::ArithmeticOverflow)?;
    reserve.fees_quote_routed_ops = reserve
        .fees_quote_routed_ops
        .checked_add(split.ops)
        .ok_or(ProgramError::ArithmeticOverflow)?;

    let quote_assets = token_amount(quote_vault)?;
    recompute_nav(&mut reserve, quote_assets, now)?;
    store_brand(account_at_mut(accounts, 6)?, &brand)?;
    store_reserve(account_at_mut(accounts, 1)?, &reserve)?;
    Ok(())
}

pub fn refresh_nav(
    program_id: &Address,
    accounts: &mut [AccountView],
    _data: &[u8],
) -> ProgramResult {
    let reserve_account = account_at(accounts, 0)?;
    let quote_vault = account_at(accounts, 1)?;
    let mut reserve = load_reserve(reserve_account, program_id)?;
    let now = Clock::get()?.unix_timestamp;
    let quote_assets = token_amount(quote_vault)?;
    recompute_nav(&mut reserve, quote_assets, now)?;
    store_reserve(account_at_mut(accounts, 0)?, &reserve)?;
    Ok(())
}

pub fn set_status(
    program_id: &Address,
    accounts: &mut [AccountView],
    data: &[u8],
) -> ProgramResult {
    let authority = account_at(accounts, 0)?;
    let reserve_account = account_at(accounts, 1)?;
    let status = read_u8(data, 0)?;
    if status > STATUS_WIND_DOWN {
        return Err(to_program_error(reserve_core::Error::InvalidParam));
    }
    let mut reserve = load_reserve(reserve_account, program_id)?;
    require_authority(&reserve, authority)?;
    reserve.status = status;
    store_reserve(account_at_mut(accounts, 1)?, &reserve)?;
    Ok(())
}

pub fn update_params(
    program_id: &Address,
    accounts: &mut [AccountView],
    data: &[u8],
) -> ProgramResult {
    let authority = account_at(accounts, 0)?;
    let reserve_account = account_at(accounts, 1)?;
    let params = read_params(data, 0)?;
    params.validate().map_err(to_program_error)?;
    if params.ratio_min > params.ratio_max {
        return Err(to_program_error(reserve_core::Error::InvalidParam));
    }
    let mut reserve = load_reserve(reserve_account, program_id)?;
    require_authority(&reserve, authority)?;
    reserve.params = params;
    store_reserve(account_at_mut(accounts, 1)?, &reserve)?;
    Ok(())
}

pub fn set_roles(program_id: &Address, accounts: &mut [AccountView], data: &[u8]) -> ProgramResult {
    let authority = account_at(accounts, 0)?;
    let reserve_account = account_at(accounts, 1)?;
    let role = read_u8(data, 0)?;
    let mut key = [0u8; 32];
    key.copy_from_slice(
        data.get(1..33)
            .ok_or(ProgramError::InvalidInstructionData)?,
    );
    if key == [0u8; 32] {
        return Err(to_program_error(reserve_core::Error::InvalidParam));
    }
    let mut reserve = load_reserve(reserve_account, program_id)?;
    require_authority(&reserve, authority)?;
    match role {
        1 => reserve.authority = key,
        2 => reserve.fulfillment = key,
        3 => reserve.attestor = key,
        _ => return Err(to_program_error(reserve_core::Error::InvalidParam)),
    }
    store_reserve(account_at_mut(accounts, 1)?, &reserve)?;
    Ok(())
}

pub fn add_liquidity(
    program_id: &Address,
    accounts: &mut [AccountView],
    data: &[u8],
) -> ProgramResult {
    let authority = account_at(accounts, 0)?;
    let reserve_account = account_at(accounts, 1)?;
    let dlmm_program = account_at(accounts, 14)?;
    let quote_vault = account_at(accounts, 15)?;
    let mut reserve = load_reserve(reserve_account, program_id)?;
    require_authority(&reserve, authority)?;
    require_key(dlmm_program, &DLMM_PROGRAM_ID)?;
    require_key(account_at(accounts, 2)?, &reserve.position)?;
    require_key(account_at(accounts, 3)?, &reserve.lb_pair)?;

    let mut parameters = [0u8; 64];
    parameters.copy_from_slice(
        data.get(33..97)
            .ok_or(ProgramError::InvalidInstructionData)?,
    );
    let slice_count = read_u8(data, 97)? as usize;
    let mut slices = [(0u8, 0u8); 8];
    if slice_count > slices.len() {
        return Err(ProgramError::InvalidInstructionData);
    }
    for (index, slot) in slices.iter_mut().take(slice_count).enumerate() {
        let offset = 98 + index * 2;
        *slot = (read_u8(data, offset)?, read_u8(data, offset + 1)?);
    }

    let args = LiquidityArgs {
        amount_x: read_u64(data, 0)?,
        amount_y: read_u64(data, 8)?,
        active_id: read_i32(data, 16)?,
        max_active_bin_slippage: read_i32(data, 20)?,
        min_bin_id: read_i32(data, 24)?,
        max_bin_id: read_i32(data, 28)?,
        strategy_type: read_u8(data, 32)?,
        parameters,
    };

    let bump = [reserve.bump];
    let seed_slices: [&[u8]; 3] = [SEED_RESERVE, reserve.base_mint.as_slice(), &bump];
    let seed_objects = [
        Seed::from(seed_slices[0]),
        Seed::from(seed_slices[1]),
        Seed::from(seed_slices[2]),
    ];
    let signer_seeds = [Signer::from(&seed_objects)];
    let remaining = accounts
        .get(16..)
        .ok_or(ProgramError::NotEnoughAccountKeys)?;
    dlmm::add_liquidity_by_strategy2(
        dlmm_program,
        account_at(accounts, 2)?,
        account_at(accounts, 3)?,
        account_at(accounts, 4)?,
        account_at(accounts, 5)?,
        account_at(accounts, 6)?,
        account_at(accounts, 7)?,
        account_at(accounts, 8)?,
        account_at(accounts, 9)?,
        account_at(accounts, 10)?,
        reserve_account,
        account_at(accounts, 11)?,
        account_at(accounts, 12)?,
        account_at(accounts, 13)?,
        remaining,
        &slices[..slice_count],
        &args,
        &signer_seeds,
    )?;

    let now = Clock::get()?.unix_timestamp;
    let quote_assets = token_amount(quote_vault)?;
    recompute_nav(&mut reserve, quote_assets, now)?;
    store_reserve(account_at_mut(accounts, 1)?, &reserve)?;
    Ok(())
}

pub fn remove_liquidity(
    program_id: &Address,
    accounts: &mut [AccountView],
    data: &[u8],
) -> ProgramResult {
    let authority = account_at(accounts, 0)?;
    let reserve_account = account_at(accounts, 1)?;
    let dlmm_program = account_at(accounts, 15)?;
    let quote_vault = account_at(accounts, 16)?;
    let mut reserve = load_reserve(reserve_account, program_id)?;
    require_authority(&reserve, authority)?;
    require_key(dlmm_program, &DLMM_PROGRAM_ID)?;
    require_key(account_at(accounts, 2)?, &reserve.position)?;
    require_key(account_at(accounts, 3)?, &reserve.lb_pair)?;

    let bin_count = read_u32(data, 0)? as usize;
    let mut bin_ids = [(0i32, 0u16); 16];
    if bin_count > bin_ids.len() {
        return Err(ProgramError::InvalidInstructionData);
    }
    let mut cursor = 4usize;
    for slot in bin_ids.iter_mut().take(bin_count) {
        *slot = (read_i32(data, cursor)?, read_u16(data, cursor + 4)?);
        cursor += 6;
    }

    let slice_count = read_u8(data, cursor)? as usize;
    let mut slices = [(0u8, 0u8); 8];
    if slice_count > slices.len() {
        return Err(ProgramError::InvalidInstructionData);
    }
    for (index, slot) in slices.iter_mut().take(slice_count).enumerate() {
        let offset = cursor + 1 + index * 2;
        *slot = (read_u8(data, offset)?, read_u8(data, offset + 1)?);
    }

    let bump = [reserve.bump];
    let seed_slices: [&[u8]; 3] = [SEED_RESERVE, reserve.base_mint.as_slice(), &bump];
    let seed_objects = [
        Seed::from(seed_slices[0]),
        Seed::from(seed_slices[1]),
        Seed::from(seed_slices[2]),
    ];
    let signer_seeds = [Signer::from(&seed_objects)];
    let remaining = accounts
        .get(17..)
        .ok_or(ProgramError::NotEnoughAccountKeys)?;
    dlmm::remove_liquidity2(
        dlmm_program,
        account_at(accounts, 2)?,
        account_at(accounts, 3)?,
        account_at(accounts, 4)?,
        account_at(accounts, 5)?,
        account_at(accounts, 6)?,
        account_at(accounts, 7)?,
        account_at(accounts, 8)?,
        account_at(accounts, 9)?,
        account_at(accounts, 10)?,
        reserve_account,
        account_at(accounts, 11)?,
        account_at(accounts, 12)?,
        account_at(accounts, 13)?,
        account_at(accounts, 14)?,
        remaining,
        &bin_ids[..bin_count],
        &slices[..slice_count],
        &signer_seeds,
    )?;

    let now = Clock::get()?.unix_timestamp;
    let quote_assets = token_amount(quote_vault)?;
    recompute_nav(&mut reserve, quote_assets, now)?;
    store_reserve(account_at_mut(accounts, 1)?, &reserve)?;
    Ok(())
}
