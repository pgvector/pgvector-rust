mod bit;
mod sparsevec;
mod vector;

#[cfg(feature = "halfvec")]
mod halfvec;

fn parse_vector<T: std::str::FromStr>(text: &str) -> Result<Vec<T>, sqlx::error::BoxDynError>
where
    T::Err: Into<sqlx::error::BoxDynError>,
{
    let elements = text
        .strip_prefix('[')
        .and_then(|s| s.strip_suffix(']'))
        .ok_or("malformed vector literal")?;
    elements
        .split(',')
        .map(|v| v.parse().map_err(Into::into))
        .collect()
}
