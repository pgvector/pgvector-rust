use crate::error::Error;

#[cfg(feature = "diesel")]
use crate::diesel_ext::sparsevec::SparseVectorType;

#[cfg(feature = "diesel")]
use diesel::{deserialize::FromSqlRow, expression::AsExpression};

/// A sparse vector.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "diesel", derive(FromSqlRow, AsExpression))]
#[cfg_attr(feature = "diesel", diesel(sql_type = SparseVectorType))]
pub struct SparseVector {
    pub(crate) dim: i32,
    pub(crate) indices: Vec<i32>,
    pub(crate) values: Vec<f32>,
}

impl SparseVector {
    /// Creates a sparse vector from a dense vector.
    pub fn from_dense(vec: &[f32]) -> SparseVector {
        let dim: i32 = vec.len().try_into().unwrap();
        let mut indices = Vec::new();
        let mut values = Vec::new();

        for (i, v) in vec.iter().enumerate() {
            if *v != 0.0 {
                indices.push(i.try_into().unwrap());
                values.push(*v);
            }
        }

        SparseVector {
            dim,
            indices,
            values,
        }
    }

    /// Creates a sparse vector from a map of non-zero elements.
    pub fn from_map<'a, I: IntoIterator<Item = (&'a i32, &'a f32)>>(
        map: I,
        dim: i32,
    ) -> Result<SparseVector, Error> {
        Self::validate_dim(dim)?;

        let mut elements: Vec<(&i32, &f32)> = map.into_iter().collect();
        elements.sort_by_key(|v| *v.0);

        let mut indices = Vec::new();
        let mut values = Vec::new();
        let mut prev_index = None;
        for (index, value) in elements {
            Self::validate_index(*index, dim)?;

            if Some(*index) == prev_index {
                return Err(Error::Argument("duplicate index"));
            }

            if *value != 0.0 {
                indices.push(*index);
                values.push(*value);
            }

            prev_index = Some(*index);
        }

        Ok(SparseVector {
            dim,
            indices,
            values,
        })
    }

    /// Returns the number of dimensions.
    pub fn dimensions(&self) -> i32 {
        self.dim
    }

    /// Returns the non-zero indices.
    pub fn indices(&self) -> &[i32] {
        &self.indices
    }

    /// Returns the non-zero values.
    pub fn values(&self) -> &[f32] {
        &self.values
    }

    /// Returns the sparse vector as a `Vec<f32>`.
    pub fn to_vec(&self) -> Vec<f32> {
        let mut vec = vec![0.0; self.dim.try_into().unwrap()];
        for (i, v) in self.indices.iter().zip(&self.values) {
            vec[usize::try_from(*i).unwrap()] = *v;
        }
        vec
    }

    #[cfg(any(feature = "postgres", feature = "sqlx", feature = "diesel", test))]
    pub(crate) fn from_binary(buf: &[u8]) -> Result<SparseVector, Error> {
        if buf.len() < 12 {
            return Err(Error::Argument("invalid length"));
        }

        let dim = i32::from_be_bytes(buf[0..4].try_into()?);

        let nnz = i32::from_be_bytes(buf[4..8].try_into()?)
            .try_into()
            .map_err(|_| Error::Argument("negative number of elements"))?;

        let unused = i32::from_be_bytes(buf[8..12].try_into()?);
        if unused != 0 {
            return Err(Error::Argument("expected unused to be 0"));
        }

        if (buf.len() - 12) / 8 != nnz || (buf.len() - 12) % 8 != 0 {
            return Err(Error::Argument("invalid length"));
        }

        let mut indices = Vec::with_capacity(nnz);
        for v in buf[12..12 + 4 * nnz].chunks_exact(4) {
            indices.push(i32::from_be_bytes(v.try_into()?));
        }

        let mut values = Vec::with_capacity(nnz);
        for v in buf[12 + 4 * nnz..].chunks_exact(4) {
            values.push(f32::from_be_bytes(v.try_into()?));
        }

        Self::validate(dim, &indices, &values)?;

        Ok(SparseVector {
            dim,
            indices,
            values,
        })
    }

    #[cfg(feature = "sqlx")]
    pub(crate) fn from_text(text: &str) -> Result<Self, Box<dyn std::error::Error + Sync + Send>> {
        let (elements, dim) = text
            .strip_prefix('{')
            .and_then(|s| s.split_once("}/"))
            .ok_or("malformed sparsevec literal")?;
        let dim = dim.parse()?;
        let mut indices = Vec::new();
        let mut values = Vec::new();
        if !elements.is_empty() {
            for element in elements.split(',') {
                let (index, value) = element
                    .split_once(':')
                    .ok_or("malformed sparsevec literal")?;
                let index = index.parse::<i32>()?;
                indices.push(index.checked_sub(1).ok_or("index out of bounds")?);
                values.push(value.parse()?);
            }
        }
        Self::validate(dim, &indices, &values)?;
        Ok(Self {
            dim,
            indices,
            values,
        })
    }

    #[cfg(any(feature = "postgres", feature = "sqlx", feature = "diesel", test))]
    pub(crate) fn to_binary(
        &self,
        mut out: impl std::io::Write,
    ) -> Result<(), Box<dyn std::error::Error + Sync + Send>> {
        let dim = self.dim;
        let nnz = self.indices.len();
        out.write_all(&dim.to_be_bytes())?;
        out.write_all(&i32::try_from(nnz)?.to_be_bytes())?;
        out.write_all(&0_i32.to_be_bytes())?;

        for v in &self.indices {
            out.write_all(&v.to_be_bytes())?;
        }

        for v in &self.values {
            out.write_all(&v.to_be_bytes())?;
        }

        Ok(())
    }

    #[cfg(any(feature = "postgres", feature = "sqlx", feature = "diesel", test))]
    fn validate(dim: i32, indices: &[i32], values: &[f32]) -> Result<(), Error> {
        Self::validate_dim(dim)?;

        for i in indices {
            Self::validate_index(*i, dim)?;
        }

        for ii in indices.windows(2) {
            if ii[0] >= ii[1] {
                if ii[0] == ii[1] {
                    return Err(Error::Argument("duplicate index"));
                } else {
                    return Err(Error::Argument("index out of order"));
                }
            }
        }

        if values.contains(&0.0) {
            return Err(Error::Argument("zero value"));
        }

        Ok(())
    }

    fn validate_dim(dim: i32) -> Result<(), Error> {
        if dim < 0 {
            return Err(Error::Argument("negative dimensions"));
        }
        Ok(())
    }

    fn validate_index(index: i32, dim: i32) -> Result<(), Error> {
        if index < 0 || index >= dim {
            return Err(Error::Argument("index out of bounds"));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use crate::{Error, SparseVector};
    use std::collections::{BTreeMap, HashMap};

    #[test]
    fn test_from_dense() {
        let vec = SparseVector::from_dense(&[1.0, 0.0, 2.0, 0.0, 3.0, 0.0]);
        assert_eq!(vec![1.0, 0.0, 2.0, 0.0, 3.0, 0.0], vec.to_vec());
        assert_eq!(6, vec.dimensions());
        assert_eq!(&[0, 2, 4], vec.indices());
        assert_eq!(&[1.0, 2.0, 3.0], vec.values());
    }

    #[test]
    fn test_from_hash_map() {
        let map = HashMap::from([(0, 1.0), (2, 2.0), (4, 3.0)]);
        let vec = SparseVector::from_map(&map, 6).unwrap();
        assert_eq!(vec![1.0, 0.0, 2.0, 0.0, 3.0, 0.0], vec.to_vec());
        assert_eq!(6, vec.dimensions());
        assert_eq!(&[0, 2, 4], vec.indices());
        assert_eq!(&[1.0, 2.0, 3.0], vec.values());
    }

    #[test]
    fn test_from_btree_map() {
        let map = BTreeMap::from([(0, 1.0), (2, 2.0), (4, 3.0)]);
        let vec = SparseVector::from_map(&map, 6).unwrap();
        assert_eq!(vec![1.0, 0.0, 2.0, 0.0, 3.0, 0.0], vec.to_vec());
        assert_eq!(6, vec.dimensions());
        assert_eq!(&[0, 2, 4], vec.indices());
        assert_eq!(&[1.0, 2.0, 3.0], vec.values());
    }

    #[test]
    fn test_from_vec_map() {
        let vec = vec![(0, 1.0), (2, 2.0), (4, 3.0)];
        let map = vec.iter().map(|v| (&v.0, &v.1));
        let vec = SparseVector::from_map(map, 6).unwrap();
        assert_eq!(vec![1.0, 0.0, 2.0, 0.0, 3.0, 0.0], vec.to_vec());
        assert_eq!(6, vec.dimensions());
        assert_eq!(&[0, 2, 4], vec.indices());
        assert_eq!(&[1.0, 2.0, 3.0], vec.values());
    }

    #[test]
    fn test_from_map_negative_index() {
        assert_eq!(
            Err(Error::Argument("index out of bounds")),
            SparseVector::from_map([(&-1, &1.0)], 1)
        );
    }

    #[test]
    fn test_from_map_negative_index_zero() {
        assert_eq!(
            Err(Error::Argument("index out of bounds")),
            SparseVector::from_map([(&-1, &0.0)], 1)
        );
    }

    #[test]
    fn test_from_map_higher_index() {
        assert_eq!(
            Err(Error::Argument("index out of bounds")),
            SparseVector::from_map([(&1, &1.0)], 1)
        );
    }

    #[test]
    fn test_from_map_negative_dimensions() {
        assert_eq!(
            Err(Error::Argument("negative dimensions")),
            SparseVector::from_map([], -1)
        );
    }

    #[test]
    fn test_from_map_duplicate_index() {
        assert_eq!(
            Err(Error::Argument("duplicate index")),
            SparseVector::from_map([(&0, &0.0), (&0, &0.0)], 1)
        );
    }

    #[test]
    fn test_from_binary() {
        let mut buf = Vec::new();
        buf.extend(6_i32.to_be_bytes());
        buf.extend(3_i32.to_be_bytes());
        buf.extend(0_i32.to_be_bytes());
        buf.extend(0_i32.to_be_bytes());
        buf.extend(2_i32.to_be_bytes());
        buf.extend(4_i32.to_be_bytes());
        buf.extend(1.0_f32.to_be_bytes());
        buf.extend(2.0_f32.to_be_bytes());
        buf.extend(3.0_f32.to_be_bytes());
        assert_eq!(
            SparseVector::from_dense(&[1.0, 0.0, 2.0, 0.0, 3.0, 0.0]),
            SparseVector::from_binary(&buf).unwrap()
        );
    }

    #[test]
    fn test_from_binary_zero_length() {
        assert_eq!(
            "invalid length",
            SparseVector::from_binary(&[]).unwrap_err().to_string()
        );
    }

    #[test]
    fn test_from_binary_negative_dimensions() {
        let mut buf = Vec::new();
        buf.extend((-1_i32).to_be_bytes());
        buf.extend(0_i32.to_be_bytes());
        buf.extend(0_i32.to_be_bytes());
        assert_eq!(
            "negative dimensions",
            SparseVector::from_binary(&buf).unwrap_err().to_string()
        );
    }

    #[test]
    fn test_from_binary_negative_nnz() {
        let mut buf = Vec::new();
        buf.extend(0_i32.to_be_bytes());
        buf.extend((-1_i32).to_be_bytes());
        buf.extend(0_i32.to_be_bytes());
        assert_eq!(
            "negative number of elements",
            SparseVector::from_binary(&buf).unwrap_err().to_string()
        );
    }

    #[test]
    fn test_from_binary_non_zero_unused() {
        let mut buf = Vec::new();
        buf.extend(0_i32.to_be_bytes());
        buf.extend(0_i32.to_be_bytes());
        buf.extend(1_i32.to_be_bytes());
        assert_eq!(
            "expected unused to be 0",
            SparseVector::from_binary(&buf).unwrap_err().to_string()
        );
    }

    #[test]
    fn test_from_binary_out_of_order_index() {
        let mut buf = Vec::new();
        buf.extend(2_i32.to_be_bytes());
        buf.extend(2_i32.to_be_bytes());
        buf.extend(0_i32.to_be_bytes());
        buf.extend(1_i32.to_be_bytes());
        buf.extend(0_i32.to_be_bytes());
        buf.extend(1.0_f32.to_be_bytes());
        buf.extend(1.0_f32.to_be_bytes());
        assert_eq!(
            "index out of order",
            SparseVector::from_binary(&buf).unwrap_err().to_string()
        );
    }

    #[test]
    fn test_from_binary_duplicate_index() {
        let mut buf = Vec::new();
        buf.extend(2_i32.to_be_bytes());
        buf.extend(2_i32.to_be_bytes());
        buf.extend(0_i32.to_be_bytes());
        buf.extend(0_i32.to_be_bytes());
        buf.extend(0_i32.to_be_bytes());
        buf.extend(1.0_f32.to_be_bytes());
        buf.extend(2.0_f32.to_be_bytes());
        assert_eq!(
            "duplicate index",
            SparseVector::from_binary(&buf).unwrap_err().to_string()
        );
    }

    #[test]
    fn test_from_binary_zero_value() {
        let mut buf = Vec::new();
        buf.extend(1_i32.to_be_bytes());
        buf.extend(1_i32.to_be_bytes());
        buf.extend(0_i32.to_be_bytes());
        buf.extend(0_i32.to_be_bytes());
        buf.extend(0.0_f32.to_be_bytes());
        assert_eq!(
            "zero value",
            SparseVector::from_binary(&buf).unwrap_err().to_string()
        );
    }

    #[test]
    fn test_to_binary() {
        let mut buf = Vec::new();
        SparseVector::from_dense(&[1.0, 0.0, 2.0, 0.0, 3.0, 0.0])
            .to_binary(&mut buf)
            .unwrap();
        let mut exp = Vec::new();
        exp.extend(6_i32.to_be_bytes());
        exp.extend(3_i32.to_be_bytes());
        exp.extend(0_i32.to_be_bytes());
        exp.extend(0_i32.to_be_bytes());
        exp.extend(2_i32.to_be_bytes());
        exp.extend(4_i32.to_be_bytes());
        exp.extend(1.0_f32.to_be_bytes());
        exp.extend(2.0_f32.to_be_bytes());
        exp.extend(3.0_f32.to_be_bytes());
        assert_eq!(exp, buf);
    }
}
