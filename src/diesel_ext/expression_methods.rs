use diesel::expression::{
    AppearsOnTable, AsExpression, Expression, SelectableExpression, ValidGrouping,
};
use diesel::internal::operators_macro::FieldAliasMapper;
use diesel::pg::Pg;
use diesel::query_builder::{AstPass, QueryFragment, QueryId};
use diesel::query_source::{Alias, AliasSource};
use diesel::result::QueryResult;
use diesel::sql_types::{DieselNumericOps, Double, SqlType};

diesel::infix_operator!(L2Distance, " <-> ", Double, backend: Pg);
diesel::infix_operator!(MaxInnerProduct, " <#> ", Double, backend: Pg);
diesel::infix_operator!(CosineDistance, " <=> ", Double, backend: Pg);
diesel::infix_operator!(L1Distance, " <+> ", Double, backend: Pg);
diesel::infix_operator!(HammingDistance, " <~> ", Double, backend: Pg);
diesel::infix_operator!(JaccardDistance, " <%> ", Double, backend: Pg);

// PostgreSQL gives arithmetic operators higher precedence than distance operators.
#[derive(Debug, Clone, Copy, QueryId, ValidGrouping, DieselNumericOps)]
pub struct Distance<T>(T);

impl<T: Expression> Expression for Distance<T> {
    type SqlType = T::SqlType;
}

impl<T: QueryFragment<Pg>> QueryFragment<Pg> for Distance<T> {
    fn walk_ast<'b>(&'b self, mut out: AstPass<'_, 'b, Pg>) -> QueryResult<()> {
        out.push_sql("(");
        self.0.walk_ast(out.reborrow())?;
        out.push_sql(")");
        Ok(())
    }
}

impl<T: AppearsOnTable<QS>, QS> AppearsOnTable<QS> for Distance<T> {}
impl<T: SelectableExpression<QS>, QS> SelectableExpression<QS> for Distance<T> {}

impl<T: FieldAliasMapper<S>, S: AliasSource> FieldAliasMapper<S> for Distance<T> {
    type Out = Distance<T::Out>;

    fn map(self, alias: &Alias<S>) -> Self::Out {
        Distance(self.0.map(alias))
    }
}

pub trait VectorExpressionMethods: Expression + Sized {
    fn l2_distance<T>(self, other: T) -> Distance<L2Distance<Self, T::Expression>>
    where
        Self::SqlType: SqlType,
        T: AsExpression<Self::SqlType>,
    {
        Distance(L2Distance::new(self, other.as_expression()))
    }

    fn max_inner_product<T>(self, other: T) -> Distance<MaxInnerProduct<Self, T::Expression>>
    where
        Self::SqlType: SqlType,
        T: AsExpression<Self::SqlType>,
    {
        Distance(MaxInnerProduct::new(self, other.as_expression()))
    }

    fn cosine_distance<T>(self, other: T) -> Distance<CosineDistance<Self, T::Expression>>
    where
        Self::SqlType: SqlType,
        T: AsExpression<Self::SqlType>,
    {
        Distance(CosineDistance::new(self, other.as_expression()))
    }

    fn l1_distance<T>(self, other: T) -> Distance<L1Distance<Self, T::Expression>>
    where
        Self::SqlType: SqlType,
        T: AsExpression<Self::SqlType>,
    {
        Distance(L1Distance::new(self, other.as_expression()))
    }

    fn hamming_distance<T>(self, other: T) -> Distance<HammingDistance<Self, T::Expression>>
    where
        Self::SqlType: SqlType,
        T: AsExpression<Self::SqlType>,
    {
        Distance(HammingDistance::new(self, other.as_expression()))
    }

    fn jaccard_distance<T>(self, other: T) -> Distance<JaccardDistance<Self, T::Expression>>
    where
        Self::SqlType: SqlType,
        T: AsExpression<Self::SqlType>,
    {
        Distance(JaccardDistance::new(self, other.as_expression()))
    }
}

impl<T: Expression> VectorExpressionMethods for T {}
