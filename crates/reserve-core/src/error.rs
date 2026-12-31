use core::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    MathOverflow,
    DivisionByZero,
    InvalidParam,
    InvalidStatus,
    StaleOracle,
    InvalidOracle,
    InvalidSignature,
    InsufficientInventory,
    EpochCapExceeded,
    RatioOutOfBounds,
    RatioMoveTooLarge,
    SolvencyBroken,
    Unauthorized,
    TicketNotOpen,
    DeadlinePassed,
    InvalidAccount,
    Unsupported,
    ZeroAmount,
}

pub type Result<T> = core::result::Result<T, Error>;

impl Error {
    pub const fn code(self) -> u32 {
        match self {
            Error::MathOverflow => 0x100,
            Error::DivisionByZero => 0x101,
            Error::InvalidParam => 0x102,
            Error::InvalidStatus => 0x103,
            Error::StaleOracle => 0x104,
            Error::InvalidOracle => 0x105,
            Error::InvalidSignature => 0x106,
            Error::InsufficientInventory => 0x107,
            Error::EpochCapExceeded => 0x108,
            Error::RatioOutOfBounds => 0x109,
            Error::RatioMoveTooLarge => 0x10a,
            Error::SolvencyBroken => 0x10b,
            Error::Unauthorized => 0x10c,
            Error::TicketNotOpen => 0x10d,
            Error::DeadlinePassed => 0x10e,
            Error::InvalidAccount => 0x10f,
            Error::Unsupported => 0x110,
            Error::ZeroAmount => 0x111,
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let name = match self {
            Error::MathOverflow => "math overflow",
            Error::DivisionByZero => "division by zero",
            Error::InvalidParam => "invalid parameter",
            Error::InvalidStatus => "invalid status",
            Error::StaleOracle => "stale oracle",
            Error::InvalidOracle => "invalid oracle",
            Error::InvalidSignature => "invalid signature",
            Error::InsufficientInventory => "insufficient inventory",
            Error::EpochCapExceeded => "epoch cap exceeded",
            Error::RatioOutOfBounds => "ratio out of bounds",
            Error::RatioMoveTooLarge => "ratio move too large",
            Error::SolvencyBroken => "solvency broken",
            Error::Unauthorized => "unauthorized",
            Error::TicketNotOpen => "ticket not open",
            Error::DeadlinePassed => "deadline passed",
            Error::InvalidAccount => "invalid account",
            Error::Unsupported => "unsupported",
            Error::ZeroAmount => "zero amount",
        };
        f.write_str(name)
    }
}
