//! Generic script runtime with scoped symbols and native binding registry.

mod binding;
mod expression;
mod host;
mod symbols;

pub use binding::NativeRegistry;
pub use host::{CurrentCall, ScriptRuntime};
pub use symbols::{ScopeId, ScriptGlobals, ScriptSymbols};

#[cfg(test)]
mod tests;
