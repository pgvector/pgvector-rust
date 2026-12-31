#![doc = include_str!("../README.md")]
#![cfg_attr(all(feature = "f16", not(feature = "halfvec")), feature(f16))]

mod bit;
mod error;
mod sparsevec;
mod vector;

pub use bit::Bit;
pub use error::Error;
pub use sparsevec::SparseVector;
pub use vector::Vector;

#[cfg(any(feature = "half", feature = "f16"))]
mod halfvec;

#[cfg(any(feature = "half", feature = "f16"))]
pub use halfvec::HalfVector;

#[cfg(feature = "postgres")]
mod postgres_ext;

#[cfg(feature = "sqlx")]
mod sqlx_ext;

#[cfg(feature = "diesel")]
mod diesel_ext;

#[cfg(feature = "diesel")]
pub mod sql_types {
    pub use super::diesel_ext::bit::BitType as Bit;
    pub use super::diesel_ext::sparsevec::SparseVectorType as SparseVector;
    pub use super::diesel_ext::vector::VectorType as Vector;

    #[cfg(any(feature = "half", feature = "f16"))]
    pub use super::diesel_ext::halfvec::HalfVectorType as HalfVector;
}

#[cfg(feature = "diesel")]
pub use diesel_ext::expression_methods::VectorExpressionMethods;
