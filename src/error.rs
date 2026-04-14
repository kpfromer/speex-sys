#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResamplerError {
    AllocFailed,
    BadState,
    InvalidArg,
    PointerOverlap,
    Overflow,
    Unknown(i32),
}

impl ResamplerError {
    pub(crate) fn from_speex(code: i32) -> Option<Self> {
        match code {
            0 => None,
            1 => Some(Self::AllocFailed),
            2 => Some(Self::BadState),
            3 => Some(Self::InvalidArg),
            4 => Some(Self::PointerOverlap),
            5 => Some(Self::Overflow),
            c => Some(Self::Unknown(c)),
        }
    }
}

impl core::fmt::Display for ResamplerError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::AllocFailed => f.write_str("allocation failed (arena exhausted?)"),
            Self::BadState => f.write_str("bad resampler state"),
            Self::InvalidArg => f.write_str("invalid argument"),
            Self::PointerOverlap => f.write_str("input and output pointers overlap"),
            Self::Overflow => f.write_str("integer overflow"),
            Self::Unknown(c) => write!(f, "unknown speex error {c}"),
        }
    }
}
