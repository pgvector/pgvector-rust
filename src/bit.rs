#[cfg(any(feature = "postgres", feature = "sqlx", feature = "diesel", test))]
use crate::error::Error;

#[cfg(feature = "diesel")]
use crate::diesel_ext::bit::BitType;

#[cfg(feature = "diesel")]
use diesel::{deserialize::FromSqlRow, expression::AsExpression};

/// A bit string.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "diesel", derive(FromSqlRow, AsExpression))]
#[cfg_attr(feature = "diesel", diesel(sql_type = BitType))]
pub struct Bit {
    pub(crate) len: usize,
    pub(crate) data: Vec<u8>,
}

impl Bit {
    /// Creates a bit string from a slice of bits.
    pub fn new(data: &[bool]) -> Bit {
        let len = data.len();
        let mut bytes = vec![0; len.div_ceil(8)];
        for (i, v) in data.iter().enumerate() {
            bytes[i / 8] |= u8::from(*v) << (7 - (i % 8));
        }
        Bit { len, data: bytes }
    }

    /// Creates a bit string from a slice of bytes.
    pub fn from_bytes(data: &[u8]) -> Bit {
        Bit {
            len: data.len().checked_mul(8).unwrap(),
            data: data.to_vec(),
        }
    }

    /// Returns the number of bits in the bit string.
    pub fn len(&self) -> usize {
        self.len
    }

    /// Returns whether the bit string is empty.
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Returns the bit string as a slice of bytes.
    pub fn as_bytes(&self) -> &[u8] {
        self.data.as_slice()
    }

    #[cfg(any(feature = "postgres", feature = "sqlx", feature = "diesel", test))]
    pub(crate) fn from_binary(buf: &[u8]) -> Result<Bit, Error> {
        if buf.len() < 4 {
            return Err(Error::Argument("invalid length"));
        }

        let len = i32::from_be_bytes(buf[0..4].try_into()?)
            .try_into()
            .map_err(|_| Error::Argument("negative length"))?;

        if buf.len() - 4 != len / 8 + usize::from(len % 8 != 0) {
            return Err(Error::Argument("invalid length"));
        }

        let mut data = buf[4..].to_vec();
        let remaining = len % 8;
        if remaining != 0 {
            data[len / 8] &= u8::MAX << (8 - remaining);
        }

        Ok(Bit { len, data })
    }

    #[cfg(any(feature = "postgres", feature = "sqlx", feature = "diesel", test))]
    pub(crate) fn to_binary(
        &self,
        mut out: impl std::io::Write,
    ) -> Result<(), Box<dyn std::error::Error + Sync + Send>> {
        let len = self.len;
        out.write_all(&i32::try_from(len)?.to_be_bytes())?;
        out.write_all(&self.data)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use crate::Bit;

    #[test]
    fn test_from_bytes() {
        let vec = Bit::from_bytes(&[0b00000000, 0b11111111]);
        assert_eq!(16, vec.len());
        assert_eq!(&[0b00000000, 0b11111111], vec.as_bytes());
    }

    #[test]
    fn test_as_bytes() {
        let vec = Bit::new(&[true, false, true]);
        assert_eq!(3, vec.len());
        assert_eq!(&[0b10100000], vec.as_bytes());
    }

    #[test]
    fn test_is_empty() {
        let vec = Bit::new(&[]);
        assert_eq!(0, vec.len());
        assert!(vec.is_empty());
    }

    #[test]
    fn test_from_binary() {
        assert_eq!(
            Bit::new(&[true, false, true]),
            Bit::from_binary(&[0, 0, 0, 3, 5 << 5]).unwrap()
        );
    }

    #[test]
    fn test_from_binary_padding() {
        assert_eq!(
            Bit::new(&[true, false, true]),
            Bit::from_binary(&[0, 0, 0, 3, 0b10111111]).unwrap()
        );
    }

    #[test]
    fn test_from_binary_zero_length() {
        assert_eq!(
            "invalid length",
            Bit::from_binary(&[]).unwrap_err().to_string()
        );
    }

    #[test]
    fn test_from_binary_missing_data() {
        assert_eq!(
            "invalid length",
            Bit::from_binary(&[0, 0, 0, 9, 0]).unwrap_err().to_string()
        );
    }

    #[test]
    fn test_from_binary_extra_data() {
        assert_eq!(
            "invalid length",
            Bit::from_binary(&[0, 0, 0, 16, 0, 0, 0])
                .unwrap_err()
                .to_string()
        );
    }

    #[test]
    fn test_to_binary() {
        let mut buf = Vec::new();
        Bit::new(&[true, false, true]).to_binary(&mut buf).unwrap();
        assert_eq!(vec![0, 0, 0, 3, 5 << 5], buf);
    }
}
