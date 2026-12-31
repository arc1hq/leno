//! Choose the column that orders a table.
//!
//! Rows stay with the host. For cell focus and ranges use
//! [`cell_range`](crate::behavior::cell_range), and for whole rows
//! [`selection`](crate::behavior::selection).
//!
//! ```
//! use leno::pattern::table::{Order, Sort};
//!
//! let mut files = [("b.txt", 20), ("a.txt", 30)];
//! let mut sort = Sort::new();
//! sort.press("name");
//! files.sort_by(|a, b| sort.apply(a.0.cmp(b.0)));
//! assert_eq!(files[0].0, "a.txt");
//! sort.press("name");
//! assert_eq!(sort.order(&"name"), Some(Order::Descending));
//! sort.press("name");
//! assert_eq!(sort.column(), None);
//! ```

#[cfg(test)]
mod tests;

use std::cmp::Ordering;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Order {
    Ascending,
    Descending,
}

impl Order {
    #[must_use]
    pub const fn flipped(self) -> Self {
        match self {
            Self::Ascending => Self::Descending,
            Self::Descending => Self::Ascending,
        }
    }
}

/// One ordered column, or none.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sort<K> {
    by: Option<(K, Order)>,
    first: Order,
}

impl<K> Default for Sort<K> {
    fn default() -> Self {
        Self::new()
    }
}

impl<K> Sort<K> {
    pub const fn new() -> Self {
        Self {
            by: None,
            first: Order::Ascending,
        }
    }

    /// Start each column from its highest value.
    #[must_use]
    pub fn descending_first(mut self) -> Self {
        self.first = Order::Descending;
        self
    }

    #[must_use]
    pub fn by(mut self, column: K, order: Order) -> Self {
        self.by = Some((column, order));
        self
    }

    pub fn column(&self) -> Option<&K> {
        self.by.as_ref().map(|(column, _)| column)
    }

    /// Turn an ascending comparison into the current order.
    pub fn apply(&self, ascending: Ordering) -> Ordering {
        match self.by {
            Some((_, Order::Descending)) => ascending.reverse(),
            Some((_, Order::Ascending)) => ascending,
            None => Ordering::Equal,
        }
    }
}

impl<K: PartialEq> Sort<K> {
    pub fn order(&self, column: &K) -> Option<Order> {
        self.by
            .as_ref()
            .filter(|(by, _)| by == column)
            .map(|(_, order)| *order)
    }

    /// Order by a column, then reverse it, then return to the host's own order.
    pub fn press(&mut self, column: K) {
        self.by = match self.order(&column) {
            None => Some((column, self.first)),
            Some(order) if order == self.first => Some((column, order.flipped())),
            Some(_) => None,
        };
    }
}
