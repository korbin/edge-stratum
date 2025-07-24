use core::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub enum ErrorCode {
    Unknown = 20,
    JobNotFound = 21,
    DuplicateShare = 22,
    LowDifficultyShare = 23,
    Unauthorized = 24,
    NotSubscribed = 25,
}

impl ErrorCode {
    pub fn as_i32(self) -> i32 {
        self as i32
    }

    pub fn from_i32(code: i32) -> Option<Self> {
        match code {
            20 => Some(Self::Unknown),
            21 => Some(Self::JobNotFound),
            22 => Some(Self::DuplicateShare),
            23 => Some(Self::LowDifficultyShare),
            24 => Some(Self::Unauthorized),
            25 => Some(Self::NotSubscribed),
            _ => None,
        }
    }
}

#[derive(Debug, Clone)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub enum Error<E> {
    Io(E),
    InvalidJson,
    InvalidResponse,
    InvalidMethod,
    InvalidParams,
    BufferTooSmall,
    UnexpectedResponse,
    ProtocolError(ErrorCode),
    InvalidState,
    InvalidHex,
    InvalidUtf8,
}

impl<E> From<E> for Error<E> {
    fn from(err: E) -> Self {
        Self::Io(err)
    }
}

impl<E> Error<E> {
    pub fn is_io(&self) -> bool {
        matches!(self, Self::Io(_))
    }

    pub fn io(&self) -> Option<&E> {
        match self {
            Self::Io(e) => Some(e),
            _ => None,
        }
    }
}

impl<E: fmt::Debug> fmt::Display for Error<E> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(e) => write!(f, "I/O error: {:?}", e),
            Self::InvalidJson => write!(f, "Invalid JSON"),
            Self::InvalidResponse => write!(f, "Invalid response"),
            Self::InvalidMethod => write!(f, "Invalid method"),
            Self::InvalidParams => write!(f, "Invalid parameters"),
            Self::BufferTooSmall => write!(f, "Buffer too small"),
            Self::UnexpectedResponse => write!(f, "Unexpected response"),
            Self::ProtocolError(code) => write!(f, "Protocol error: {:?}", code),
            Self::InvalidState => write!(f, "Invalid state"),
            Self::InvalidHex => write!(f, "Invalid hex string"),
            Self::InvalidUtf8 => write!(f, "Invalid UTF-8"),
        }
    }
}

#[cfg(feature = "std")]
impl<E: fmt::Debug> std::error::Error for Error<E> {}

pub type Result<T, E> = core::result::Result<T, Error<E>>;
