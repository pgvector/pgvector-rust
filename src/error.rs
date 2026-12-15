use std::error;
use std::fmt;

/// An error.
#[derive(Debug, Eq, PartialEq)]
pub enum Error {
    Argument(&'static str),
}

impl error::Error for Error {}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match *self {
            Error::Argument(err) => f.write_str(err),
        }
    }
}
