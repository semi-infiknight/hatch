use pinocchio::{error::ProgramError, sysvars::instructions::Instructions, AccountView};
use reserve_core::constants::{ATTEST_PAYLOAD_LEN, ED25519_PROGRAM_ID};
use reserve_core::digest::AttestPayload;

pub fn verify(
    instructions_sysvar: &AccountView,
    payload: &[u8],
    signature: &[u8],
    attestor: &[u8; 32],
) -> Result<AttestPayload, ProgramError> {
    if payload.len() != ATTEST_PAYLOAD_LEN || signature.len() != 64 {
        return Err(ProgramError::InvalidInstructionData);
    }
    let instructions = Instructions::try_from(instructions_sysvar)?;
    let previous = instructions.get_instruction_relative(-1)?;
    if previous.get_program_id().as_array() != &ED25519_PROGRAM_ID {
        return Err(ProgramError::InvalidInstructionData);
    }
    let data = previous.get_instruction_data();
    if data.len() < 16 {
        return Err(ProgramError::InvalidInstructionData);
    }
    if data[0] != 1 {
        return Err(ProgramError::InvalidInstructionData);
    }
    let signature_offset = u16::from_le_bytes([data[2], data[3]]) as usize;
    let signature_index = u16::from_le_bytes([data[4], data[5]]);
    let pubkey_offset = u16::from_le_bytes([data[6], data[7]]) as usize;
    let pubkey_index = u16::from_le_bytes([data[8], data[9]]);
    let message_offset = u16::from_le_bytes([data[10], data[11]]) as usize;
    let message_size = u16::from_le_bytes([data[12], data[13]]) as usize;
    let message_index = u16::from_le_bytes([data[14], data[15]]);

    if signature_index != u16::MAX || pubkey_index != u16::MAX || message_index != u16::MAX {
        return Err(ProgramError::InvalidInstructionData);
    }

    let signature_end = signature_offset
        .checked_add(64)
        .ok_or(ProgramError::InvalidInstructionData)?;
    let pubkey_end = pubkey_offset
        .checked_add(32)
        .ok_or(ProgramError::InvalidInstructionData)?;
    let message_end = message_offset
        .checked_add(message_size)
        .ok_or(ProgramError::InvalidInstructionData)?;

    if data.get(signature_offset..signature_end) != Some(signature) {
        return Err(ProgramError::Custom(0x120));
    }
    if data.get(pubkey_offset..pubkey_end) != Some(attestor.as_slice()) {
        return Err(ProgramError::Custom(0x121));
    }
    if data.get(message_offset..message_end) != Some(payload) {
        return Err(ProgramError::Custom(0x122));
    }

    AttestPayload::decode(payload).map_err(crate::error::to_program_error)
}
