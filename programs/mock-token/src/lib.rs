#![cfg_attr(not(feature = "host"), no_std)]

use pinocchio::{
    entrypoint, error::ProgramError, nostd_panic_handler, AccountView, Address, ProgramResult,
};

entrypoint!(process_instruction);
nostd_panic_handler!();

const TRANSFER: u8 = 3;
const MINT_TO: u8 = 7;
const BURN: u8 = 8;

const MINT_AUTHORITY: usize = 4;
const MINT_SUPPLY: usize = 36;
const ACCOUNT_MINT: usize = 0;
const ACCOUNT_OWNER: usize = 32;
const ACCOUNT_AMOUNT: usize = 64;

fn read_u64(data: &[u8], offset: usize) -> Result<u64, ProgramError> {
    let slice = data
        .get(offset..offset + 8)
        .ok_or(ProgramError::InvalidInstructionData)?;
    let mut out = [0u8; 8];
    out.copy_from_slice(slice);
    Ok(u64::from_le_bytes(out))
}

fn write_u64(data: &mut [u8], offset: usize, value: u64) -> Result<(), ProgramError> {
    let slice = data
        .get_mut(offset..offset + 8)
        .ok_or(ProgramError::InvalidAccountData)?;
    slice.copy_from_slice(&value.to_le_bytes());
    Ok(())
}

fn mint_authority(data: &[u8]) -> Option<[u8; 32]> {
    if data.len() < 36 {
        return None;
    }
    let tag = u32::from_le_bytes([data[0], data[1], data[2], data[3]]);
    if tag != 1 {
        return None;
    }
    let mut key = [0u8; 32];
    key.copy_from_slice(&data[MINT_AUTHORITY..MINT_AUTHORITY + 32]);
    Some(key)
}

fn account_owner(data: &[u8]) -> Option<[u8; 32]> {
    if data.len() < ACCOUNT_OWNER + 32 {
        return None;
    }
    let mut key = [0u8; 32];
    key.copy_from_slice(&data[ACCOUNT_OWNER..ACCOUNT_OWNER + 32]);
    Some(key)
}

fn split3(
    accounts: &mut [AccountView],
) -> Result<(&mut AccountView, &mut AccountView, &mut AccountView), ProgramError> {
    let (first, rest) = accounts
        .split_first_mut()
        .ok_or(ProgramError::NotEnoughAccountKeys)?;
    let (second, rest) = rest
        .split_first_mut()
        .ok_or(ProgramError::NotEnoughAccountKeys)?;
    let (third, _) = rest
        .split_first_mut()
        .ok_or(ProgramError::NotEnoughAccountKeys)?;
    Ok((first, second, third))
}

fn process_transfer(accounts: &mut [AccountView], amount: u64) -> ProgramResult {
    let (source, destination, authority) = split3(accounts)?;

    if !authority.is_signer() {
        return Err(ProgramError::MissingRequiredSignature);
    }
    {
        let data = source.try_borrow()?;
        if account_owner(&data) != Some(*authority.address().as_array()) {
            return Err(ProgramError::Custom(7));
        }
        if read_u64(&data, ACCOUNT_AMOUNT)? < amount {
            return Err(ProgramError::Custom(1));
        }
    }
    {
        let source_data = source.try_borrow()?;
        let destination_data = destination.try_borrow()?;
        if source_data[ACCOUNT_MINT..ACCOUNT_MINT + 32]
            != destination_data[ACCOUNT_MINT..ACCOUNT_MINT + 32]
        {
            return Err(ProgramError::Custom(3));
        }
    }

    let source_amount = read_u64(&source.try_borrow()?, ACCOUNT_AMOUNT)?;
    let destination_amount = read_u64(&destination.try_borrow()?, ACCOUNT_AMOUNT)?;
    write_u64(
        &mut source.try_borrow_mut()?,
        ACCOUNT_AMOUNT,
        source_amount - amount,
    )?;
    write_u64(
        &mut destination.try_borrow_mut()?,
        ACCOUNT_AMOUNT,
        destination_amount + amount,
    )?;
    Ok(())
}

fn process_mint_to(accounts: &mut [AccountView], amount: u64) -> ProgramResult {
    let (mint, destination, authority) = split3(accounts)?;

    if !authority.is_signer() {
        return Err(ProgramError::MissingRequiredSignature);
    }
    {
        let data = mint.try_borrow()?;
        if mint_authority(&data) != Some(*authority.address().as_array()) {
            return Err(ProgramError::Custom(7));
        }
    }

    let supply = read_u64(&mint.try_borrow()?, MINT_SUPPLY)?;
    let destination_amount = read_u64(&destination.try_borrow()?, ACCOUNT_AMOUNT)?;
    write_u64(&mut mint.try_borrow_mut()?, MINT_SUPPLY, supply + amount)?;
    write_u64(
        &mut destination.try_borrow_mut()?,
        ACCOUNT_AMOUNT,
        destination_amount + amount,
    )?;
    Ok(())
}

fn process_burn(accounts: &mut [AccountView], amount: u64) -> ProgramResult {
    let (source, mint, authority) = split3(accounts)?;

    if !authority.is_signer() {
        return Err(ProgramError::MissingRequiredSignature);
    }
    {
        let data = source.try_borrow()?;
        if account_owner(&data) != Some(*authority.address().as_array()) {
            return Err(ProgramError::Custom(7));
        }
        if read_u64(&data, ACCOUNT_AMOUNT)? < amount {
            return Err(ProgramError::Custom(1));
        }
    }

    let supply = read_u64(&mint.try_borrow()?, MINT_SUPPLY)?;
    let source_amount = read_u64(&source.try_borrow()?, ACCOUNT_AMOUNT)?;
    write_u64(&mut mint.try_borrow_mut()?, MINT_SUPPLY, supply - amount)?;
    write_u64(
        &mut source.try_borrow_mut()?,
        ACCOUNT_AMOUNT,
        source_amount - amount,
    )?;
    Ok(())
}

pub fn process_instruction(
    _program_id: &Address,
    accounts: &mut [AccountView],
    data: &[u8],
) -> ProgramResult {
    let (tag, rest) = data
        .split_first()
        .ok_or(ProgramError::InvalidInstructionData)?;
    let amount = read_u64(rest, 0)?;
    match *tag {
        TRANSFER => process_transfer(accounts, amount),
        MINT_TO => process_mint_to(accounts, amount),
        BURN => process_burn(accounts, amount),
        _ => Err(ProgramError::InvalidInstructionData),
    }
}
