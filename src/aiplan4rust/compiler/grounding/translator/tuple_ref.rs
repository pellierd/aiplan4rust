use crate::aiplan4rust::compiler::grounding::analysis::reachability::datalog::core::Tuple;
use crate::aiplan4rust::support::lang::ObjectId;
use std::cmp::Ordering;
use std::hash::{Hash, Hasher};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TupleRef<'a, S> {
    pub symbol: S,
    pub args: &'a [ObjectId],
}

impl<'a, S> TupleRef<'a, S> {
    #[inline]
    pub const fn new(symbol: S, args: &'a [ObjectId]) -> Self {
        Self { symbol, args }
    }

    #[inline]
    pub const fn symbol(&self) -> S
    where
        S: Copy,
    {
        self.symbol
    }

    #[inline]
    pub const fn args(&self) -> &'a [ObjectId] {
        self.args
    }
}

impl<'a, S> From<&'a Tuple<S>> for TupleRef<'a, S>
where
    S: Copy,
{
    #[inline]
    fn from(tuple: &'a Tuple<S>) -> Self {
        Self {
            symbol: tuple.symbol(),
            args: tuple.arguments(),
        }
    }
}

impl<S: Hash> Hash for TupleRef<'_, S> {
    #[inline]
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.symbol.hash(state);
        self.args.hash(state);
    }
}

impl<S: Ord> Ord for TupleRef<'_, S> {
    #[inline]
    fn cmp(&self, other: &Self) -> Ordering {
        self.symbol
            .cmp(&other.symbol)
            .then_with(|| self.args.cmp(other.args))
    }
}

impl<S: Ord> PartialOrd for TupleRef<'_, S> {
    #[inline]
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}
