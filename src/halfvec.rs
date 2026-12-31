use std::io::Write;

use crate::Error;

#[cfg(feature = "half")]
use half::f16;

#[cfg(feature = "diesel")]
use crate::diesel_ext::halfvec::HalfVectorType;

#[cfg(feature = "diesel")]
use diesel::{deserialize::FromSqlRow, expression::AsExpression};

/// A half vector.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "diesel", derive(FromSqlRow, AsExpression))]
#[cfg_attr(feature = "diesel", diesel(sql_type = HalfVectorType))]
pub struct HalfVector(pub(crate) Vec<f16>);

impl From<Vec<f16>> for HalfVector {
    fn from(v: Vec<f16>) -> Self {
        HalfVector(v)
    }
}

impl From<HalfVector> for Vec<f16> {
    fn from(val: HalfVector) -> Self {
        val.0
    }
}

#[cfg(all(feature = "f16", not(feature = "halfvec")))]
pub(crate) trait FromF32 {
    fn from_f32(x: f32) -> f16;
}

#[cfg(all(feature = "f16", not(feature = "halfvec")))]
impl FromF32 for f16 {
    fn from_f32(x: f32) -> f16 {
        x as f16
    }
}

impl HalfVector {
    /// Creates a half vector from a `f32` slice.
    pub fn from_f32_slice(slice: &[f32]) -> HalfVector {
        HalfVector(slice.iter().map(|v| f16::from_f32(*v)).collect())
    }

    /// Returns a copy of the half vector as a `Vec<f16>`.
    pub fn to_vec(&self) -> Vec<f16> {
        self.0.clone()
    }

    /// Returns the half vector as a slice.
    pub fn as_slice(&self) -> &[f16] {
        self.0.as_slice()
    }

    /// Creates a half vector from a binary representation.
    pub fn from_binary(buf: &[u8]) -> Result<HalfVector, Error> {
        if buf.len() < 4 {
            return Err(Error::Argument("invalid length"));
        }

        let dim = i16::from_be_bytes(buf[0..2].try_into()?)
            .try_into()
            .map_err(|_| Error::Argument("negative dimensions"))?;

        let unused = i16::from_be_bytes(buf[2..4].try_into()?);
        if unused != 0 {
            return Err(Error::Argument("expected unused to be 0"));
        }

        if (buf.len() - 4) / 2 != dim || buf.len() % 2 != 0 {
            return Err(Error::Argument("invalid length"));
        }

        let mut vec = Vec::with_capacity(dim);
        for v in buf[4..].chunks_exact(2) {
            vec.push(f16::from_be_bytes(v.try_into()?));
        }

        Ok(HalfVector(vec))
    }

    /// Writes the binary representation of the half vector.
    pub fn write_binary<W: Write>(&self, buf: &mut W) -> Result<(), Error> {
        let dim =
            i16::try_from(self.0.len()).map_err(|_| Error::Argument("too many dimensions"))?;

        buf.write_all(&dim.to_be_bytes())?;
        buf.write_all(&0_i16.to_be_bytes())?;

        for v in &self.0 {
            buf.write_all(&v.to_be_bytes())?;
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use crate::HalfVector;

    #[cfg(all(feature = "f16", not(feature = "halfvec")))]
    use crate::halfvec::FromF32;

    #[cfg(feature = "half")]
    use half::f16;

    #[test]
    fn test_into() {
        let vec = HalfVector::from(vec![
            f16::from_f32(1.0),
            f16::from_f32(2.0),
            f16::from_f32(3.0),
        ]);
        let f16_vec: Vec<f16> = vec.into();
        assert_eq!(
            f16_vec,
            vec![f16::from_f32(1.0), f16::from_f32(2.0), f16::from_f32(3.0)]
        );
    }

    #[test]
    fn test_to_vec() {
        let vec = HalfVector::from_f32_slice(&[1.0, 2.0, 3.0]);
        assert_eq!(
            vec.to_vec(),
            vec![f16::from_f32(1.0), f16::from_f32(2.0), f16::from_f32(3.0)]
        );
    }

    #[test]
    fn test_as_slice() {
        let vec = HalfVector::from_f32_slice(&[1.0, 2.0, 3.0]);
        assert_eq!(
            vec.as_slice(),
            &[f16::from_f32(1.0), f16::from_f32(2.0), f16::from_f32(3.0)]
        );
    }

    #[test]
    fn test_from_binary() {
        let mut buf = Vec::new();
        buf.extend(3_i16.to_be_bytes());
        buf.extend(0_i16.to_be_bytes());
        buf.extend(f16::from_f32(1.0).to_be_bytes());
        buf.extend(f16::from_f32(2.0).to_be_bytes());
        buf.extend(f16::from_f32(3.0).to_be_bytes());
        assert_eq!(
            HalfVector::from_f32_slice(&[1.0, 2.0, 3.0]),
            HalfVector::from_binary(&buf).unwrap()
        );
    }

    #[test]
    fn test_from_binary_zero_length() {
        assert_eq!(
            "invalid length",
            HalfVector::from_binary(&[]).unwrap_err().to_string()
        );
    }

    #[test]
    fn test_from_binary_missing_data() {
        let mut buf = Vec::new();
        buf.extend(2_i16.to_be_bytes());
        buf.extend(0_i16.to_be_bytes());
        buf.extend(f16::from_f32(1.0).to_be_bytes());
        assert_eq!(
            "invalid length",
            HalfVector::from_binary(&buf).unwrap_err().to_string()
        );
    }

    #[test]
    fn test_from_binary_extra_data() {
        let mut buf = Vec::new();
        buf.extend(2_i16.to_be_bytes());
        buf.extend(0_i16.to_be_bytes());
        buf.extend(f16::from_f32(1.0).to_be_bytes());
        buf.extend(f16::from_f32(2.0).to_be_bytes());
        buf.extend(f16::from_f32(3.0).to_be_bytes());
        assert_eq!(
            "invalid length",
            HalfVector::from_binary(&buf).unwrap_err().to_string()
        );
    }

    #[test]
    fn test_from_binary_negative_dimensions() {
        let mut buf = Vec::new();
        buf.extend((-1_i16).to_be_bytes());
        buf.extend(0_i16.to_be_bytes());
        assert_eq!(
            "negative dimensions",
            HalfVector::from_binary(&buf).unwrap_err().to_string()
        );
    }

    #[test]
    fn test_from_binary_non_zero_unused() {
        let mut buf = Vec::new();
        buf.extend(0_i16.to_be_bytes());
        buf.extend(1_i16.to_be_bytes());
        assert_eq!(
            "expected unused to be 0",
            HalfVector::from_binary(&buf).unwrap_err().to_string()
        );
    }

    #[test]
    fn test_write_binary() {
        let mut buf = Vec::new();
        HalfVector::from_f32_slice(&[1.0, 2.0, 3.0])
            .write_binary(&mut buf)
            .unwrap();
        let mut exp = Vec::new();
        exp.extend(3_i16.to_be_bytes());
        exp.extend(0_i16.to_be_bytes());
        exp.extend(f16::from_f32(1.0).to_be_bytes());
        exp.extend(f16::from_f32(2.0).to_be_bytes());
        exp.extend(f16::from_f32(3.0).to_be_bytes());
        assert_eq!(exp, buf);
    }
}
