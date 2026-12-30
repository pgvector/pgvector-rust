#[cfg(any(feature = "postgres", feature = "sqlx", feature = "diesel", test))]
use crate::error::Error;

#[cfg(feature = "diesel")]
use crate::diesel_ext::vector::VectorType;

#[cfg(feature = "diesel")]
use diesel::{deserialize::FromSqlRow, expression::AsExpression};

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

/// A vector.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "diesel", derive(FromSqlRow, AsExpression))]
#[cfg_attr(feature = "diesel", diesel(sql_type = VectorType))]
#[cfg_attr(feature = "serde", derive(Deserialize, Serialize))]
pub struct Vector(pub(crate) Vec<f32>);

impl From<Vec<f32>> for Vector {
    fn from(v: Vec<f32>) -> Self {
        Vector(v)
    }
}

impl From<Vector> for Vec<f32> {
    fn from(val: Vector) -> Self {
        val.0
    }
}

impl Vector {
    /// Returns a copy of the vector as a `Vec<f32>`.
    pub fn to_vec(&self) -> Vec<f32> {
        self.0.clone()
    }

    /// Returns the vector as a slice.
    pub fn as_slice(&self) -> &[f32] {
        self.0.as_slice()
    }

    #[cfg(any(feature = "postgres", feature = "sqlx", feature = "diesel", test))]
    pub(crate) fn from_binary(buf: &[u8]) -> Result<Vector, Error> {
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

        if (buf.len() - 4) / 4 != dim || buf.len() % 4 != 0 {
            return Err(Error::Argument("invalid length"));
        }

        let mut vec = Vec::with_capacity(dim);
        for v in buf[4..].chunks_exact(4) {
            vec.push(f32::from_be_bytes(v.try_into()?));
        }

        Ok(Vector(vec))
    }

    #[cfg(any(feature = "postgres", feature = "sqlx", feature = "diesel", test))]
    pub(crate) fn to_binary(&self, mut out: impl std::io::Write) -> Result<(), Error> {
        let dim = self.0.len();
        out.write_all(
            &i16::try_from(dim)
                .map_err(|_| Error::Argument("too many dimensions"))?
                .to_be_bytes(),
        )?;
        out.write_all(&0_i16.to_be_bytes())?;

        for v in &self.0 {
            out.write_all(&v.to_be_bytes())?;
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use crate::Vector;

    #[test]
    fn test_into() {
        let vec = Vector::from(vec![1.0, 2.0, 3.0]);
        let f32_vec: Vec<f32> = vec.into();
        assert_eq!(f32_vec, vec![1.0, 2.0, 3.0]);
    }

    #[test]
    fn test_to_vec() {
        let vec = Vector::from(vec![1.0, 2.0, 3.0]);
        assert_eq!(vec.to_vec(), vec![1.0, 2.0, 3.0]);
    }

    #[test]
    fn test_as_slice() {
        let vec = Vector::from(vec![1.0, 2.0, 3.0]);
        assert_eq!(vec.as_slice(), &[1.0, 2.0, 3.0]);
    }

    #[cfg(feature = "serde")]
    #[test]
    fn test_serialize() {
        let vec = Vector::from(vec![1.0, 2.0, 3.0]);
        let json = serde_json::to_string(&vec).unwrap();
        assert_eq!(json, "[1.0,2.0,3.0]");
    }

    #[cfg(feature = "serde")]
    #[test]
    fn test_deserialize() {
        let json = "[1.0,2.0,3.0]";
        let vec: Vector = serde_json::from_str(json).unwrap();
        assert_eq!(vec, Vector::from(vec![1.0, 2.0, 3.0]));
    }

    #[test]
    fn test_from_binary() {
        let mut buf = Vec::new();
        buf.extend(3_i16.to_be_bytes());
        buf.extend(0_i16.to_be_bytes());
        buf.extend(1.0_f32.to_be_bytes());
        buf.extend(2.0_f32.to_be_bytes());
        buf.extend(3.0_f32.to_be_bytes());
        assert_eq!(
            Vector::from(vec![1.0, 2.0, 3.0]),
            Vector::from_binary(&buf).unwrap()
        );
    }

    #[test]
    fn test_from_binary_zero_length() {
        assert_eq!(
            "invalid length",
            Vector::from_binary(&[]).unwrap_err().to_string()
        );
    }

    #[test]
    fn test_from_binary_missing_data() {
        let mut buf = Vec::new();
        buf.extend(2_i16.to_be_bytes());
        buf.extend(0_i16.to_be_bytes());
        buf.extend(1.0_f32.to_be_bytes());
        assert_eq!(
            "invalid length",
            Vector::from_binary(&buf).unwrap_err().to_string()
        );
    }

    #[test]
    fn test_from_binary_extra_data() {
        let mut buf = Vec::new();
        buf.extend(2_i16.to_be_bytes());
        buf.extend(0_i16.to_be_bytes());
        buf.extend(1.0_f32.to_be_bytes());
        buf.extend(2.0_f32.to_be_bytes());
        buf.extend(3.0_f32.to_be_bytes());
        assert_eq!(
            "invalid length",
            Vector::from_binary(&buf).unwrap_err().to_string()
        );
    }

    #[test]
    fn test_from_binary_negative_dimensions() {
        let mut buf = Vec::new();
        buf.extend((-1_i16).to_be_bytes());
        buf.extend(0_i16.to_be_bytes());
        assert_eq!(
            "negative dimensions",
            Vector::from_binary(&buf).unwrap_err().to_string()
        );
    }

    #[test]
    fn test_from_binary_non_zero_unused() {
        let mut buf = Vec::new();
        buf.extend(0_i16.to_be_bytes());
        buf.extend(1_i16.to_be_bytes());
        assert_eq!(
            "expected unused to be 0",
            Vector::from_binary(&buf).unwrap_err().to_string()
        );
    }

    #[test]
    fn test_to_binary() {
        let mut buf = Vec::new();
        Vector::from(vec![1.0, 2.0, 3.0])
            .to_binary(&mut buf)
            .unwrap();
        let mut exp = Vec::new();
        exp.extend(3_i16.to_be_bytes());
        exp.extend(0_i16.to_be_bytes());
        exp.extend(1.0_f32.to_be_bytes());
        exp.extend(2.0_f32.to_be_bytes());
        exp.extend(3.0_f32.to_be_bytes());
        assert_eq!(exp, buf);
    }
}
