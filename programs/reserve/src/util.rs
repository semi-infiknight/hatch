use pinocchio::{
    cpi::{invoke_signed, Signer},
    error::ProgramError,
    instruction::{InstructionAccount, InstructionView},
    AccountView, Address, ProgramResult,
};
use reserve_core::{
    constants::{TOKEN_2022_PROGRAM_ID, TOKEN_PROGRAM_ID},
    state::{BrandVault, Reserve, Ticket},
};

use crate::error::to_program_error;

pub fn account_at(accounts: &[AccountView], index: usize) -> Result<&AccountView, ProgramError> {
    accounts
        .get(index)
        .ok_or(ProgramError::NotEnoughAccountKeys)
}

pub fn account_at_mut(
    accounts: &mut [AccountView],
    index: usize,
) -> Result<&mut AccountView, ProgramError> {
    accounts
        .get_mut(index)
        .ok_or(ProgramError::NotEnoughAccountKeys)
}

pub fn require_signer(account: &AccountView) -> Result<(), ProgramError> {
    if !account.is_signer() {
        return Err(ProgramError::MissingRequiredSignature);
    }
    Ok(())
}

pub fn require_key(account: &AccountView, key: &[u8; 32]) -> Result<(), ProgramError> {
    if account.address().as_array() != key {
        return Err(ProgramError::InvalidAccountData);
    }
    Ok(())
}

pub fn require_token_program(account: &AccountView) -> Result<(), ProgramError> {
    let key = account.address().as_array();
    if key != &TOKEN_PROGRAM_ID && key != &TOKEN_2022_PROGRAM_ID {
        return Err(ProgramError::IncorrectProgramId);
    }
    Ok(())
}

pub fn require_pda(
    seeds: &[&[u8]],
    account: &AccountView,
    program_id: &Address,
) -> Result<u8, ProgramError> {
    let (expected, bump) = Address::find_program_address(seeds, program_id);
    if expected.as_array() != account.address().as_array() {
        return Err(ProgramError::InvalidAccountData);
    }
    Ok(bump)
}

pub fn load_reserve(account: &AccountView, program_id: &Address) -> Result<Reserve, ProgramError> {
    if !account.owned_by(program_id) {
        return Err(ProgramError::IncorrectProgramId);
    }
    let data = account.try_borrow()?;
    if data.len() < Reserve::SIZE {
        return Err(ProgramError::InvalidAccountData);
    }
    Reserve::read(&data).map_err(to_program_error)
}

pub fn store_reserve(account: &mut AccountView, reserve: &Reserve) -> Result<(), ProgramError> {
    let mut data = account.try_borrow_mut()?;
    reserve.write(&mut data).map_err(to_program_error)?;
    Ok(())
}

pub fn load_ticket(account: &AccountView, program_id: &Address) -> Result<Ticket, ProgramError> {
    if !account.owned_by(program_id) {
        return Err(ProgramError::IncorrectProgramId);
    }
    let data = account.try_borrow()?;
    if data.len() < Ticket::SIZE {
        return Err(ProgramError::InvalidAccountData);
    }
    Ticket::read(&data).map_err(to_program_error)
}

pub fn store_ticket(account: &mut AccountView, ticket: &Ticket) -> Result<(), ProgramError> {
    let mut data = account.try_borrow_mut()?;
    ticket.write(&mut data).map_err(to_program_error)?;
    Ok(())
}

pub fn load_brand(account: &AccountView, program_id: &Address) -> Result<BrandVault, ProgramError> {
    if !account.owned_by(program_id) {
        return Err(ProgramError::IncorrectProgramId);
    }
    let data = account.try_borrow()?;
    if data.len() < BrandVault::SIZE {
        return Err(ProgramError::InvalidAccountData);
    }
    BrandVault::read(&data).map_err(to_program_error)
}

pub fn store_brand(account: &mut AccountView, brand: &BrandVault) -> Result<(), ProgramError> {
    let mut data = account.try_borrow_mut()?;
    brand.write(&mut data).map_err(to_program_error)?;
    Ok(())
}

pub struct MintInfo {
    pub authority: Option<[u8; 32]>,
    pub supply: u64,
    pub decimals: u8,
}

pub struct TokenInfo {
    pub mint: [u8; 32],
    pub owner: [u8; 32],
    pub amount: u64,
}

pub fn mint_info(account: &AccountView) -> Result<MintInfo, ProgramError> {
    let data = account.try_borrow()?;
    if data.len() < 82 {
        return Err(ProgramError::InvalidAccountData);
    }
    let tag = u32::from_le_bytes([data[0], data[1], data[2], data[3]]);
    let mut authority = [0u8; 32];
    authority.copy_from_slice(&data[4..36]);
    let mut supply = [0u8; 8];
    supply.copy_from_slice(&data[36..44]);
    let mut decimals = [0u8; 1];
    decimals.copy_from_slice(&data[44..45]);
    Ok(MintInfo {
        authority: if tag == 1 { Some(authority) } else { None },
        supply: u64::from_le_bytes(supply),
        decimals: decimals[0],
    })
}

pub fn token_info(account: &AccountView) -> Result<TokenInfo, ProgramError> {
    let data = account.try_borrow()?;
    if data.len() < 165 {
        return Err(ProgramError::InvalidAccountData);
    }
    let mut mint = [0u8; 32];
    mint.copy_from_slice(&data[0..32]);
    let mut owner = [0u8; 32];
    owner.copy_from_slice(&data[32..64]);
    let mut amount = [0u8; 8];
    amount.copy_from_slice(&data[64..72]);
    Ok(TokenInfo {
        mint,
        owner,
        amount: u64::from_le_bytes(amount),
    })
}

pub fn token_amount(account: &AccountView) -> Result<u64, ProgramError> {
    Ok(token_info(account)?.amount)
}

pub fn transfer_tokens(
    token_program: &AccountView,
    source: &AccountView,
    destination: &AccountView,
    authority: &AccountView,
    amount: u64,
    signers: &[Signer],
) -> ProgramResult {
    let mut data = [0u8; 9];
    data[0] = 3;
    data[1..].copy_from_slice(&amount.to_le_bytes());
    let accounts = [
        InstructionAccount::writable(source.address()),
        InstructionAccount::writable(destination.address()),
        InstructionAccount::readonly_signer(authority.address()),
    ];
    let instruction = InstructionView {
        program_id: token_program.address(),
        data: &data,
        accounts: &accounts,
    };
    let views: [&AccountView; 3] = [source, destination, authority];
    invoke_signed(&instruction, &views, signers)
}

pub fn burn_tokens(
    token_program: &AccountView,
    source: &AccountView,
    mint: &AccountView,
    authority: &AccountView,
    amount: u64,
    signers: &[Signer],
) -> ProgramResult {
    let mut data = [0u8; 9];
    data[0] = 8;
    data[1..].copy_from_slice(&amount.to_le_bytes());
    let accounts = [
        InstructionAccount::writable(source.address()),
        InstructionAccount::writable(mint.address()),
        InstructionAccount::readonly_signer(authority.address()),
    ];
    let instruction = InstructionView {
        program_id: token_program.address(),
        data: &data,
        accounts: &accounts,
    };
    let views: [&AccountView; 3] = [source, mint, authority];
    invoke_signed(&instruction, &views, signers)
}

pub fn mint_to(
    token_program: &AccountView,
    mint: &AccountView,
    destination: &AccountView,
    authority: &AccountView,
    amount: u64,
    signers: &[Signer],
) -> ProgramResult {
    let mut data = [0u8; 9];
    data[0] = 7;
    data[1..].copy_from_slice(&amount.to_le_bytes());
    let accounts = [
        InstructionAccount::writable(mint.address()),
        InstructionAccount::writable(destination.address()),
        InstructionAccount::readonly_signer(authority.address()),
    ];
    let instruction = InstructionView {
        program_id: token_program.address(),
        data: &data,
        accounts: &accounts,
    };
    let views: [&AccountView; 3] = [mint, destination, authority];
    invoke_signed(&instruction, &views, signers)
}

pub fn read_u64(data: &[u8], offset: usize) -> Result<u64, ProgramError> {
    let end = offset
        .checked_add(8)
        .ok_or(ProgramError::InvalidInstructionData)?;
    let slice = data
        .get(offset..end)
        .ok_or(ProgramError::InvalidInstructionData)?;
    let mut out = [0u8; 8];
    out.copy_from_slice(slice);
    Ok(u64::from_le_bytes(out))
}
