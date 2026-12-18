// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

//! Formal deprecation path for public functions (#1150).
//!
//! The admin marks a public function as deprecated with `deprecate_function`,
//! naming its replacement and the ledger from which it may be removed. A
//! deprecated function keeps working exactly as before; the only difference is
//! that every call also emits a `fn_deprecated` event, so callers and
//! monitoring can see continued use before the function is finally removed.
//!
//! A function opts in by calling [`notice`] with its own name as its first
//! statement; the call is a single storage read and does nothing until the
//! function has been marked. The minimum notice period before removal is
//! enforced on-chain (see [`MIN_NOTICE_LEDGERS`]) and documented in
//! `docs/CONTRACT_FUNCTION_DEPRECATION.md`.

use crate::errors::PoolError;
use crate::events::emit_event;
use crate::{LendingPoolContract, LendingPoolContractArgs, LendingPoolContractClient};
use soroban_sdk::{contractimpl, contracttype, Env, Symbol};

/// Minimum notice between marking a function deprecated and the ledger from
/// which it may be removed: 180 days at 5 seconds per ledger.
pub const MIN_NOTICE_LEDGERS: u32 = 3_110_400;

#[contracttype]
#[derive(Clone)]
pub enum DeprecationKey {
    /// Deprecation notice for a public function, keyed by its name.
    Notice(Symbol),
}

/// A deprecation notice.
#[contracttype]
#[derive(Clone, Debug, PartialEq)]
pub struct DeprecationNotice {
    /// Name of the function callers should migrate to.
    pub replacement: Symbol,
    /// Ledger sequence from which the function may be removed.
    pub removal_ledger: u32,
    /// Ledger sequence at which the notice was published.
    pub deprecated_ledger: u32,
}

/// Emit a deprecation event if `function` has been marked deprecated. Call it
/// first in a function that may one day be deprecated; it never changes the
/// function's result.
pub(crate) fn notice(env: &Env, function: &str) {
    let name = Symbol::new(env, function);
    let found: Option<DeprecationNotice> = env
        .storage()
        .persistent()
        .get(&DeprecationKey::Notice(name.clone()));
    if let Some(found) = found {
        emit_event(
            env,
            1,
            (Symbol::new(env, "fn_deprecated"), name),
            (found.replacement, found.removal_ledger),
        );
    }
}

#[contractimpl]
impl LendingPoolContract {
    /// Mark `function` as deprecated in favour of `replacement`, removable
    /// from ledger `removal_ledger`. Admin-only.
    ///
    /// The removal ledger must be at least `MIN_NOTICE_LEDGERS` ahead, so
    /// every deprecation gives callers the full minimum notice. Marking an
    /// already deprecated function again can only move its removal later,
    /// never earlier.
    pub fn deprecate_function(
        env: Env,
        function: Symbol,
        replacement: Symbol,
        removal_ledger: u32,
    ) -> Result<(), PoolError> {
        let config = Self::read_config(&env)?;
        Self::authorize_admin_action(&env, &config.admin, "deprecate_function");

        let now = env.ledger().sequence();
        if function == replacement || removal_ledger < now.saturating_add(MIN_NOTICE_LEDGERS) {
            return Err(PoolError::InvalidAmount);
        }
        let key = DeprecationKey::Notice(function.clone());
        let existing: Option<DeprecationNotice> = env.storage().persistent().get(&key);
        if let Some(existing) = &existing {
            if removal_ledger < existing.removal_ledger {
                return Err(PoolError::InvalidAmount);
            }
        }
        env.storage().persistent().set(
            &key,
            &DeprecationNotice {
                replacement: replacement.clone(),
                removal_ledger,
                deprecated_ledger: existing.map_or(now, |e| e.deprecated_ledger),
            },
        );
        emit_event(
            &env,
            1,
            (Symbol::new(&env, "fn_deprec_set"), function),
            (replacement, removal_ledger),
        );
        Ok(())
    }

    /// The deprecation notice for `function`, or `None` if it is not
    /// deprecated.
    pub fn get_deprecation(env: Env, function: Symbol) -> Option<DeprecationNotice> {
        env.storage()
            .persistent()
            .get(&DeprecationKey::Notice(function))
    }
}
