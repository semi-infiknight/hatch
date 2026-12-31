use pinocchio::{
    cpi::{invoke_signed_with_bounds, Signer},
    error::ProgramError,
    instruction::{InstructionAccount, InstructionView},
    AccountView, ProgramResult,
};

pub const CLAIM_FEE2: [u8; 8] = [112, 191, 101, 171, 28, 144, 127, 187];
pub const ADD_LIQUIDITY_BY_STRATEGY2: [u8; 8] = [3, 221, 149, 218, 111, 141, 118, 213];
pub const REMOVE_LIQUIDITY2: [u8; 8] = [230, 215, 82, 127, 241, 101, 227, 146];

const MAX_CPI_ACCOUNTS: usize = 20;

pub struct LiquidityArgs {
    pub amount_x: u64,
    pub amount_y: u64,
    pub active_id: i32,
    pub max_active_bin_slippage: i32,
    pub min_bin_id: i32,
    pub max_bin_id: i32,
    pub strategy_type: u8,
    pub parameters: [u8; 64],
}

fn claim_fee_data(
    min_bin_id: i32,
    max_bin_id: i32,
    slices: &[(u8, u8)],
) -> Result<([u8; 40], usize), ProgramError> {
    let mut data = [0u8; 40];
    data[0..8].copy_from_slice(&CLAIM_FEE2);
    data[8..12].copy_from_slice(&min_bin_id.to_le_bytes());
    data[12..16].copy_from_slice(&max_bin_id.to_le_bytes());
    let mut cursor = 16usize;
    push_slices(&mut data, &mut cursor, slices)?;
    Ok((data, cursor))
}

#[allow(clippy::too_many_arguments)]
pub fn claim_fee2(
    dlmm_program: &AccountView,
    lb_pair: &AccountView,
    position: &AccountView,
    sender: &AccountView,
    reserve_x: &AccountView,
    reserve_y: &AccountView,
    user_token_x: &AccountView,
    user_token_y: &AccountView,
    token_x_mint: &AccountView,
    token_y_mint: &AccountView,
    token_program_x: &AccountView,
    token_program_y: &AccountView,
    memo_program: &AccountView,
    event_authority: &AccountView,
    remaining: &[AccountView],
    slices: &[(u8, u8)],
    min_bin_id: i32,
    max_bin_id: i32,
    signers: &[Signer],
) -> ProgramResult {
    let (data, len) = claim_fee_data(min_bin_id, max_bin_id, slices)?;
    let total = 14 + remaining.len();
    if total > MAX_CPI_ACCOUNTS {
        return Err(ProgramError::InvalidArgument);
    }
    let fixed = [
        InstructionAccount::writable(lb_pair.address()),
        InstructionAccount::writable(position.address()),
        InstructionAccount::readonly_signer(sender.address()),
        InstructionAccount::writable(reserve_x.address()),
        InstructionAccount::writable(reserve_y.address()),
        InstructionAccount::writable(user_token_x.address()),
        InstructionAccount::writable(user_token_y.address()),
        InstructionAccount::readonly(token_x_mint.address()),
        InstructionAccount::readonly(token_y_mint.address()),
        InstructionAccount::readonly(token_program_x.address()),
        InstructionAccount::readonly(token_program_y.address()),
        InstructionAccount::readonly(memo_program.address()),
        InstructionAccount::readonly(event_authority.address()),
        InstructionAccount::readonly(dlmm_program.address()),
    ];
    let mut views: [&AccountView; MAX_CPI_ACCOUNTS] = [dlmm_program; MAX_CPI_ACCOUNTS];
    views[0] = lb_pair;
    views[1] = position;
    views[2] = sender;
    views[3] = reserve_x;
    views[4] = reserve_y;
    views[5] = user_token_x;
    views[6] = user_token_y;
    views[7] = token_x_mint;
    views[8] = token_y_mint;
    views[9] = token_program_x;
    views[10] = token_program_y;
    views[11] = memo_program;
    views[12] = event_authority;
    views[13] = dlmm_program;
    for (index, account) in remaining.iter().enumerate() {
        views[14 + index] = account;
    }
    let mut all: [InstructionAccount; MAX_CPI_ACCOUNTS] =
        core::array::from_fn(|_| InstructionAccount::readonly(dlmm_program.address()));
    for (index, account) in fixed.iter().enumerate() {
        all[index] =
            InstructionAccount::new(account.address, account.is_writable, account.is_signer);
    }
    for (index, account) in remaining.iter().enumerate() {
        all[14 + index] = InstructionAccount::new(account.address(), account.is_writable(), false);
    }
    let instruction = InstructionView {
        program_id: dlmm_program.address(),
        data: &data[..len],
        accounts: &all[..total],
    };
    invoke_signed_with_bounds::<MAX_CPI_ACCOUNTS, _>(&instruction, &views[..total], signers)
}

fn push_slices(
    data: &mut [u8],
    cursor: &mut usize,
    slices: &[(u8, u8)],
) -> Result<(), ProgramError> {
    let count = slices.len() as u32;
    let end = cursor
        .checked_add(4)
        .and_then(|value| value.checked_add(slices.len() * 2))
        .ok_or(ProgramError::InvalidInstructionData)?;
    if end > data.len() {
        return Err(ProgramError::InvalidInstructionData);
    }
    data[*cursor..*cursor + 4].copy_from_slice(&count.to_le_bytes());
    *cursor += 4;
    for slice in slices {
        data[*cursor] = slice.0;
        data[*cursor + 1] = slice.1;
        *cursor += 2;
    }
    Ok(())
}

pub fn add_liquidity_data(
    args: &LiquidityArgs,
    slices: &[(u8, u8)],
) -> Result<[u8; 160], ProgramError> {
    let mut data = [0u8; 160];
    data[0..8].copy_from_slice(&ADD_LIQUIDITY_BY_STRATEGY2);
    data[8..16].copy_from_slice(&args.amount_x.to_le_bytes());
    data[16..24].copy_from_slice(&args.amount_y.to_le_bytes());
    data[24..28].copy_from_slice(&args.active_id.to_le_bytes());
    data[28..32].copy_from_slice(&args.max_active_bin_slippage.to_le_bytes());
    data[32..36].copy_from_slice(&args.min_bin_id.to_le_bytes());
    data[36..40].copy_from_slice(&args.max_bin_id.to_le_bytes());
    data[40] = args.strategy_type;
    data[41..105].copy_from_slice(&args.parameters);
    let mut cursor = 105usize;
    push_slices(&mut data, &mut cursor, slices)?;
    Ok(data)
}

#[allow(clippy::too_many_arguments)]
pub fn add_liquidity_by_strategy2(
    dlmm_program: &AccountView,
    position: &AccountView,
    lb_pair: &AccountView,
    bitmap_extension: &AccountView,
    user_token_x: &AccountView,
    user_token_y: &AccountView,
    reserve_x: &AccountView,
    reserve_y: &AccountView,
    token_x_mint: &AccountView,
    token_y_mint: &AccountView,
    sender: &AccountView,
    token_x_program: &AccountView,
    token_y_program: &AccountView,
    event_authority: &AccountView,
    remaining: &[AccountView],
    slices: &[(u8, u8)],
    args: &LiquidityArgs,
    signers: &[Signer],
) -> ProgramResult {
    let data = add_liquidity_data(args, slices)?;
    let fixed = [
        InstructionAccount::writable(position.address()),
        InstructionAccount::writable(lb_pair.address()),
        InstructionAccount::readonly(bitmap_extension.address()),
        InstructionAccount::writable(user_token_x.address()),
        InstructionAccount::writable(user_token_y.address()),
        InstructionAccount::writable(reserve_x.address()),
        InstructionAccount::writable(reserve_y.address()),
        InstructionAccount::readonly(token_x_mint.address()),
        InstructionAccount::readonly(token_y_mint.address()),
        InstructionAccount::readonly_signer(sender.address()),
        InstructionAccount::readonly(token_x_program.address()),
        InstructionAccount::readonly(token_y_program.address()),
        InstructionAccount::readonly(event_authority.address()),
        InstructionAccount::readonly(dlmm_program.address()),
    ];
    let mut views: [&AccountView; MAX_CPI_ACCOUNTS] = [dlmm_program; MAX_CPI_ACCOUNTS];
    let total = 14 + remaining.len();
    if total > MAX_CPI_ACCOUNTS {
        return Err(ProgramError::InvalidArgument);
    }
    views[0] = position;
    views[1] = lb_pair;
    views[2] = bitmap_extension;
    views[3] = user_token_x;
    views[4] = user_token_y;
    views[5] = reserve_x;
    views[6] = reserve_y;
    views[7] = token_x_mint;
    views[8] = token_y_mint;
    views[9] = sender;
    views[10] = token_x_program;
    views[11] = token_y_program;
    views[12] = event_authority;
    views[13] = dlmm_program;
    for (index, account) in remaining.iter().enumerate() {
        views[14 + index] = account;
    }
    let mut all: [InstructionAccount; MAX_CPI_ACCOUNTS] =
        core::array::from_fn(|_| InstructionAccount::readonly(dlmm_program.address()));
    for (index, account) in fixed.iter().enumerate() {
        all[index] =
            InstructionAccount::new(account.address, account.is_writable, account.is_signer);
    }
    for (index, account) in remaining.iter().enumerate() {
        all[14 + index] = InstructionAccount::writable(account.address());
    }
    let instruction = InstructionView {
        program_id: dlmm_program.address(),
        data: &data,
        accounts: &all[..total],
    };
    invoke_signed_with_bounds::<MAX_CPI_ACCOUNTS, _>(&instruction, &views[..total], signers)
}

#[allow(clippy::too_many_arguments)]
pub fn remove_liquidity2(
    dlmm_program: &AccountView,
    position: &AccountView,
    lb_pair: &AccountView,
    bitmap_extension: &AccountView,
    user_token_x: &AccountView,
    user_token_y: &AccountView,
    reserve_x: &AccountView,
    reserve_y: &AccountView,
    token_x_mint: &AccountView,
    token_y_mint: &AccountView,
    sender: &AccountView,
    token_x_program: &AccountView,
    token_y_program: &AccountView,
    memo_program: &AccountView,
    event_authority: &AccountView,
    remaining: &[AccountView],
    bin_ids: &[(i32, u16)],
    slices: &[(u8, u8)],
    signers: &[Signer],
) -> ProgramResult {
    let mut data = [0u8; 160];
    data[0..8].copy_from_slice(&REMOVE_LIQUIDITY2);
    let mut cursor = 8usize;
    let count = bin_ids.len() as u32;
    data[cursor..cursor + 4].copy_from_slice(&count.to_le_bytes());
    cursor += 4;
    for (bin_id, bps) in bin_ids {
        if cursor + 6 > data.len() {
            return Err(ProgramError::InvalidInstructionData);
        }
        data[cursor..cursor + 4].copy_from_slice(&bin_id.to_le_bytes());
        data[cursor + 4..cursor + 6].copy_from_slice(&bps.to_le_bytes());
        cursor += 6;
    }
    push_slices(&mut data, &mut cursor, slices)?;

    let fixed = [
        InstructionAccount::writable(position.address()),
        InstructionAccount::writable(lb_pair.address()),
        InstructionAccount::readonly(bitmap_extension.address()),
        InstructionAccount::writable(user_token_x.address()),
        InstructionAccount::writable(user_token_y.address()),
        InstructionAccount::writable(reserve_x.address()),
        InstructionAccount::writable(reserve_y.address()),
        InstructionAccount::readonly(token_x_mint.address()),
        InstructionAccount::readonly(token_y_mint.address()),
        InstructionAccount::readonly_signer(sender.address()),
        InstructionAccount::readonly(token_x_program.address()),
        InstructionAccount::readonly(token_y_program.address()),
        InstructionAccount::readonly(memo_program.address()),
        InstructionAccount::readonly(event_authority.address()),
        InstructionAccount::readonly(dlmm_program.address()),
    ];
    let mut views: [&AccountView; MAX_CPI_ACCOUNTS] = [dlmm_program; MAX_CPI_ACCOUNTS];
    let total = 15 + remaining.len();
    if total > MAX_CPI_ACCOUNTS {
        return Err(ProgramError::InvalidArgument);
    }
    views[0] = position;
    views[1] = lb_pair;
    views[2] = bitmap_extension;
    views[3] = user_token_x;
    views[4] = user_token_y;
    views[5] = reserve_x;
    views[6] = reserve_y;
    views[7] = token_x_mint;
    views[8] = token_y_mint;
    views[9] = sender;
    views[10] = token_x_program;
    views[11] = token_y_program;
    views[12] = memo_program;
    views[13] = event_authority;
    views[14] = dlmm_program;
    for (index, account) in remaining.iter().enumerate() {
        views[15 + index] = account;
    }
    let mut all: [InstructionAccount; MAX_CPI_ACCOUNTS] =
        core::array::from_fn(|_| InstructionAccount::readonly(dlmm_program.address()));
    for (index, account) in fixed.iter().enumerate() {
        all[index] =
            InstructionAccount::new(account.address, account.is_writable, account.is_signer);
    }
    for (index, account) in remaining.iter().enumerate() {
        all[15 + index] = InstructionAccount::writable(account.address());
    }
    let instruction = InstructionView {
        program_id: dlmm_program.address(),
        data: &data[..cursor],
        accounts: &all[..total],
    };
    invoke_signed_with_bounds::<MAX_CPI_ACCOUNTS, _>(&instruction, &views[..total], signers)
}
