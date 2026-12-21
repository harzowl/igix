//! Script symbol storage with global and task-local scopes.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use crate::value::Value;

/// Stable identifier for one task-local script symbol scope.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ScopeId {
    /// One-based scope identifier allocated in creation order.
    pub raw: u64,
}

/// Shareable handle to one mission-wide global symbol table.
#[derive(Debug, Clone, Default)]
pub struct ScriptGlobals {
    /// Global script values shared by cooperating mission script runtimes.
    values: Arc<Mutex<BTreeMap<String, Value>>>,
}

impl ScriptGlobals {
    /// Creates an empty shared global symbol table.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Stores one global script value.
    pub fn set(&self, name: String, value: Value) {
        self.values
            .lock()
            .expect("script globals lock")
            .insert(name, value);
    }

    /// Stores one global script value without allocating when the name exists.
    pub fn set_ref(&self, name: &str, value: Value) {
        let mut values = self.values.lock().expect("script globals lock");

        if let Some(slot) = values.get_mut(name) {
            *slot = value;
        } else {
            values.insert(name.to_owned(), value);
        }
    }

    /// Reads one global script value.
    #[must_use]
    pub fn get(&self, name: &str) -> Option<Value> {
        self.values
            .lock()
            .expect("script globals lock")
            .get(name)
            .cloned()
    }

    /// Reports whether one global symbol is present.
    #[must_use]
    pub fn contains(&self, name: &str) -> bool {
        self.values
            .lock()
            .expect("script globals lock")
            .contains_key(name)
    }

    /// Clears every global script value.
    pub fn clear(&self) {
        self.values.lock().expect("script globals lock").clear();
    }
}

/// Script-visible values stored in global and nested task scopes.
#[derive(Debug, Clone, Default)]
pub struct ScriptSymbols {
    /// Shared global script values.
    globals: ScriptGlobals,

    /// Values declared in each task scope.
    scopes: BTreeMap<ScopeId, BTreeMap<String, Value>>,

    /// Active innermost-to-outermost scope stack.
    active: Vec<ScopeId>,

    /// Next scope identifier to allocate.
    next_scope: u64,
}

impl ScriptSymbols {
    /// Creates an empty symbol store.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates a symbol store sharing one mission-wide global table.
    #[must_use]
    pub fn with_globals(globals: ScriptGlobals) -> Self {
        Self {
            globals,
            ..Self::default()
        }
    }

    /// Returns the shareable global symbol table handle.
    #[must_use]
    pub fn shared_globals(&self) -> ScriptGlobals {
        self.globals.clone()
    }

    /// Allocates a persistent task-local scope.
    pub fn create_scope(&mut self) -> ScopeId {
        self.next_scope += 1;

        let id = ScopeId {
            raw: self.next_scope,
        };

        self.scopes.insert(id, BTreeMap::new());

        id
    }

    /// Reports whether a scope identifier exists.
    #[must_use]
    pub fn has_scope(&self, id: ScopeId) -> bool {
        self.scopes.contains_key(&id)
    }

    /// Pushes an existing scope onto the active lookup stack.
    pub fn push_scope(&mut self, id: ScopeId) -> bool {
        if !self.scopes.contains_key(&id) {
            return false;
        }

        self.active.push(id);

        true
    }

    /// Pops the innermost active scope, returning its identifier.
    pub fn pop_scope(&mut self) -> Option<ScopeId> {
        self.active.pop()
    }

    /// Returns the currently active scope identifier when one is pushed.
    #[must_use]
    pub fn active_scope(&self) -> Option<ScopeId> {
        self.active.last().copied()
    }

    /// Clears all global and scoped symbol values while keeping scope ids.
    pub fn clear_values(&mut self) {
        self.globals.clear();

        for scope in self.scopes.values_mut() {
            scope.clear();
        }
    }

    /// Removes one inactive task scope and its stored values.
    pub fn remove_scope(&mut self, id: ScopeId) -> bool {
        if self.active.contains(&id) {
            return false;
        }

        self.scopes.remove(&id).is_some()
    }

    /// Sets one global script value.
    pub fn set_global(&mut self, name: impl Into<String>, value: Value) {
        self.globals.set(name.into(), value);
    }

    /// Sets one global script value using a borrowed name, reusing its key.
    pub fn set_global_ref(&mut self, name: &str, value: Value) {
        self.globals.set_ref(name, value);
    }

    /// Returns one global script value.
    #[must_use]
    pub fn global(&self, name: &str) -> Option<Value> {
        self.globals.get(name)
    }

    /// Sets one value in an existing task scope.
    pub fn set_scope(&mut self, id: ScopeId, name: impl Into<String>, value: Value) -> bool {
        let Some(scope) = self.scopes.get_mut(&id) else {
            return false;
        };

        scope.insert(name.into(), value);

        true
    }

    /// Sets one value in an existing task scope without reallocating existing keys.
    pub fn set_scope_ref(&mut self, id: ScopeId, name: &str, value: Value) -> bool {
        let Some(scope) = self.scopes.get_mut(&id) else {
            return false;
        };

        if let Some(slot) = scope.get_mut(name) {
            *slot = value;
        } else {
            scope.insert(name.to_owned(), value);
        }

        true
    }

    /// Returns one value from an existing task scope.
    #[must_use]
    pub fn scope_value(&self, id: ScopeId, name: &str) -> Option<&Value> {
        self.scopes.get(&id).and_then(|scope| scope.get(name))
    }

    /// Reads one symbol through active scopes then globals.
    #[must_use]
    pub fn read(&self, name: &str) -> Option<Value> {
        for id in self.active.iter().rev() {
            if let Some(value) = self.scopes.get(id).and_then(|scope| scope.get(name)) {
                return Some(value.clone());
            }
        }

        self.globals.get(name)
    }

    /// Writes one symbol to the nearest existing active/global binding or innermost scope.
    pub fn write(&mut self, name: &str, value: Value) -> Value {
        if let Some(id) = self.find_active_binding(name) {
            self.set_scope_ref(id, name, value.clone());

            return value;
        }

        if self.globals.contains(name) {
            self.globals.set_ref(name, value.clone());

            return value;
        }

        if let Some(id) = self.active.last().copied() {
            self.set_scope_ref(id, name, value.clone());
        } else {
            self.globals.set_ref(name, value.clone());
        }

        value
    }

    /// Finds the innermost active scope containing a symbol.
    fn find_active_binding(&self, name: &str) -> Option<ScopeId> {
        self.active.iter().rev().copied().find(|id| {
            self.scopes
                .get(id)
                .is_some_and(|scope| scope.contains_key(name))
        })
    }
}
