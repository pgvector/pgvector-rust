use sqlx::encode::IsNull;
use sqlx::error::BoxDynError;
use sqlx::postgres::{PgArgumentBuffer, PgHasArrayType, PgTypeInfo, PgValueFormat, PgValueRef};
use sqlx::{Decode, Encode, Postgres, Type};
use std::convert::TryFrom;

use crate::Bit;

impl Type<Postgres> for Bit {
    fn type_info() -> PgTypeInfo {
        PgTypeInfo::with_name("bit")
    }
}

impl Encode<'_, Postgres> for Bit {
    fn encode_by_ref(&self, buf: &mut PgArgumentBuffer) -> Result<IsNull, BoxDynError> {
        let len = self.len;
        buf.extend(&i32::try_from(len)?.to_be_bytes());
        buf.extend(&self.data);
        Ok(IsNull::No)
    }
}

impl Decode<'_, Postgres> for Bit {
    fn decode(value: PgValueRef<'_>) -> Result<Self, BoxDynError> {
        match value.format() {
            PgValueFormat::Binary => Bit::from_sql(value.as_bytes()?),
            PgValueFormat::Text => {
                let text = value.as_str()?;
                let mut bits = Vec::with_capacity(text.len());
                for b in text.bytes() {
                    bits.push(match b {
                        b'0' => false,
                        b'1' => true,
                        _ => return Err("invalid bit".into()),
                    });
                }
                Ok(Bit::new(&bits))
            }
        }
    }
}

impl PgHasArrayType for Bit {
    fn array_type_info() -> PgTypeInfo {
        PgTypeInfo::array_of("bit")
    }
}

#[cfg(test)]
mod tests {
    use crate::Bit;
    use sqlx::postgres::PgPoolOptions;
    use sqlx::{Executor, Row};

    #[tokio::test]
    async fn it_works() -> Result<(), sqlx::Error> {
        let pool = PgPoolOptions::new()
            .max_connections(1)
            .connect("postgres://localhost/pgvector_rust_test")
            .await?;

        sqlx::query("CREATE EXTENSION IF NOT EXISTS vector")
            .execute(&pool)
            .await?;
        sqlx::query("DROP TABLE IF EXISTS sqlx_bit_items")
            .execute(&pool)
            .await?;
        sqlx::query("CREATE TABLE sqlx_bit_items (id bigserial PRIMARY KEY, embedding bit(9))")
            .execute(&pool)
            .await?;

        let vec = Bit::new(&[false, true, false, true, false, false, false, false, true]);
        let vec2 = Bit::new(&[false, false, true, false, false, false, false, false, true]);
        sqlx::query("INSERT INTO sqlx_bit_items (embedding) VALUES ($1), ($2), (NULL)")
            .bind(&vec)
            .bind(&vec2)
            .execute(&pool)
            .await?;

        let query_vec = Bit::new(&[false, true, false, true, false, false, false, false, true]);
        let row =
            sqlx::query("SELECT embedding FROM sqlx_bit_items ORDER BY embedding <~> $1 LIMIT 1")
                .bind(query_vec)
                .fetch_one(&pool)
                .await?;
        let res_vec: Bit = row.try_get("embedding").unwrap();
        assert_eq!(vec, res_vec);
        assert_eq!(&[0b01010000, 0b10000000], res_vec.as_bytes());

        let row = pool
            .fetch_one("SELECT embedding FROM sqlx_bit_items ORDER BY id LIMIT 1")
            .await?;
        assert_eq!(vec, row.try_get::<Bit, _>(0)?);

        let null_row =
            sqlx::query("SELECT embedding FROM sqlx_bit_items WHERE embedding IS NULL LIMIT 1")
                .fetch_one(&pool)
                .await?;
        let null_res: Option<Bit> = null_row.try_get("embedding").unwrap();
        assert!(null_res.is_none());

        // ensures binary format is correct
        let text_row =
            sqlx::query("SELECT embedding::text FROM sqlx_bit_items ORDER BY id LIMIT 1")
                .fetch_one(&pool)
                .await?;
        let text_res: String = text_row.try_get("embedding").unwrap();
        assert_eq!("010100001", text_res);

        sqlx::query("ALTER TABLE sqlx_bit_items ADD COLUMN factors bit(9)[]")
            .execute(&pool)
            .await?;

        let vecs = &[vec, vec2];
        sqlx::query("INSERT INTO sqlx_bit_items (factors) VALUES ($1)")
            .bind(vecs)
            .execute(&pool)
            .await?;

        Ok(())
    }
}
