use std::array::TryFromSliceError;
use std::error;
use std::fmt;

/// An error.
#[derive(Debug)]
pub enum Error {
    Argument(&'static str),
    Io(std::io::Error),
}

impl error::Error for Error {}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match *self {
            Error::Argument(err) => f.write_str(err),
            Error::Io(ref err) => write!(f, "{}", err),
        }
    }
}

impl From<std::io::Error> for Error {
    fn from(err: std::io::Error) -> Self {
        Self::Io(err)
    }
}

// TODO remove
impl From<TryFromSliceError> for Error {
    fn from(_: TryFromSliceError) -> Self {
        Self::Argument("invalid length")
    }
}
