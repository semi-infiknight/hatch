use pinocchio::error::ProgramError;
use reserve_core::error::Error as CoreError;

pub fn to_program_error(error: CoreError) -> ProgramError {
    ProgramError::Custom(error.code())
}
