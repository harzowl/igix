//! Input binding token lists accepted from configuration strings and arrays.

use std::convert::Infallible;
use std::fmt;
use std::str::FromStr;

use serde::de::{self, SeqAccess, Visitor};
use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// Ordered input binding tokens for one action.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BindingList {
    /// Binding tokens in declaration order.
    tokens: Vec<String>,
}

impl BindingList {
    /// Builds a binding list from token values.
    pub fn from_tokens<I, S>(tokens: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        Self {
            tokens: tokens.into_iter().map(Into::into).collect(),
        }
    }

    /// Returns the binding tokens in declaration order.
    #[must_use]
    pub fn tokens(&self) -> &[String] {
        &self.tokens
    }

    /// Splits a comma-separated configuration string into binding tokens.
    fn parse_text(value: &str) -> Self {
        Self::from_tokens(value.split(',').map(str::trim))
    }
}

impl fmt::Display for BindingList {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.tokens.join(", "))
    }
}

impl FromStr for BindingList {
    type Err = Infallible;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        Ok(Self::parse_text(value))
    }
}

impl From<&str> for BindingList {
    fn from(value: &str) -> Self {
        Self::parse_text(value)
    }
}

impl From<String> for BindingList {
    fn from(value: String) -> Self {
        Self::parse_text(&value)
    }
}

impl Serialize for BindingList {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        if self.tokens.len() == 1 {
            return serializer.serialize_str(&self.tokens[0]);
        }

        serializer.collect_seq(&self.tokens)
    }
}

impl<'de> Deserialize<'de> for BindingList {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        deserializer.deserialize_any(BindingListVisitor)
    }
}

/// Visitor accepting either a comma-separated string or a sequence.
struct BindingListVisitor;

impl<'de> Visitor<'de> for BindingListVisitor {
    type Value = BindingList;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("a comma-separated binding string or list of binding strings")
    }

    fn visit_str<E>(self, value: &str) -> Result<Self::Value, E>
    where
        E: de::Error,
    {
        Ok(BindingList::parse_text(value))
    }

    fn visit_seq<A>(self, mut sequence: A) -> Result<Self::Value, A::Error>
    where
        A: SeqAccess<'de>,
    {
        let mut tokens = Vec::new();

        while let Some(token) = sequence.next_element::<String>()? {
            tokens.push(token);
        }

        Ok(BindingList::from_tokens(tokens))
    }
}
