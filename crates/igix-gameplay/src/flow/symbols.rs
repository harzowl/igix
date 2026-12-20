//! Task expression evaluation and script symbol synchronization for mission flow.

use igix_task::Scalar;

use crate::error::{GameplayError, GameplayErrorKind};

use super::runtime::MissionFlowRuntime;

impl MissionFlowRuntime {
    /// Evaluates one task expression with current symbols and `this` aliases.
    pub(super) fn evaluate_task_expression(
        &mut self,
        index: usize,
        expression_index: usize,
    ) -> Result<Scalar, GameplayError> {
        let scope = self.tasks[index].scope;

        if let Err(error) = self.script.push_scope(scope) {
            return Err(GameplayError::at(
                GameplayErrorKind::InvalidValue,
                &self.tasks[index].script_name,
                expression_index,
                format!("flow expression scope failed: {error}"),
            ));
        }

        let result = {
            let expression = &self.tasks[index].expressions[expression_index].expression;

            self.script.evaluate_parsed_expression(expression)
        };
        let popped = self.script.pop_scope();

        let scalar = result.map_err(|error| {
            GameplayError::at(
                GameplayErrorKind::InvalidValue,
                &self.tasks[index].script_name,
                expression_index,
                format!("flow expression failed: {error}"),
            )
        })?;

        popped.map_err(|error| {
            GameplayError::at(
                GameplayErrorKind::InvalidValue,
                &self.tasks[index].script_name,
                expression_index,
                format!("flow expression scope failed: {error}"),
            )
        })?;

        Ok(scalar)
    }

    /// Reads one bool flag from one task.
    pub(super) fn task_flag(&self, index: usize, name: &str) -> bool {
        self.tasks
            .get(index)
            .and_then(|task| task.flags.get(name))
            .copied()
            .unwrap_or(false)
    }

    /// Publishes task-local flags and integers to global and scoped symbols.
    pub(super) fn sync_task_symbols(&mut self, index: usize) {
        let missing: Vec<String> = {
            let task = &self.tasks[index];

            task.flags
                .keys()
                .chain(task.integers.keys())
                .chain(task.reals.keys())
                .filter(|name| !task.symbol_keys.contains_key(name.as_str()))
                .cloned()
                .collect()
        };

        for name in &missing {
            self.tasks[index].ensure_symbol_key(name);
        }

        let scope = self.tasks[index].scope;
        let flags = std::mem::take(&mut self.tasks[index].flags);
        let integers = std::mem::take(&mut self.tasks[index].integers);
        let reals = std::mem::take(&mut self.tasks[index].reals);

        {
            let keys = &self.tasks[index].symbol_keys;
            let script = &mut self.script;
            let values = flags
                .iter()
                .map(|(name, value)| (name, Scalar::Bool { value: *value }))
                .chain(
                    integers
                        .iter()
                        .map(|(name, value)| (name, Scalar::Int { value: *value })),
                )
                .chain(
                    reals
                        .iter()
                        .map(|(name, value)| (name, Scalar::Float { value: *value })),
                );

            for (name, value) in values {
                let Some(key) = keys.get(name) else {
                    continue;
                };
                let runtime_value = value.to_runtime_value();

                script.set_global_symbol_ref(&key.global, runtime_value.clone());
                script.set_scope_symbol_ref(scope, name, runtime_value.clone());
                script.set_scope_symbol_ref(scope, &key.this_scoped, runtime_value);
            }
        }

        self.tasks[index].flags = flags;
        self.tasks[index].integers = integers;
        self.tasks[index].reals = reals;
    }

    /// Publishes static authored task text fields to qualified global symbols.
    pub(super) fn sync_task_texts(&mut self, index: usize) {
        let script_name = self.tasks[index].script_name.clone();
        let texts: Vec<(String, String)> = self.tasks[index]
            .texts
            .iter()
            .map(|(name, value)| (name.clone(), value.clone()))
            .collect();

        for (name, value) in texts {
            let key = format!("{script_name}.{name}");

            self.script
                .set_global_symbol_ref(&key, Scalar::Text { value }.to_runtime_value());
        }
    }
}
