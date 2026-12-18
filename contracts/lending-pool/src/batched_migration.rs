// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

//! Batched storage migration helper (#1165).
//!
//! An upgrade that has to transform stored entries, rather than just add
//! fields with defaults, cannot always do so in one transaction: a pool with a
//! lot of state would run out of resources. This helper walks the loan index in
//! bounded batches across repeated calls, tracking progress with a stored
//! cursor.
//!
//! * The admin starts a migration with `start_batched_migration`, fixing the
//!   batch size.
//! * Anyone may then call `migration_step` until it reports complete. The
//!   cursor is stored, so each call resumes exactly where the last stopped and
//!   no entry is processed twice.
//! * While a migration is running, functions that depend on the migrated data
//!   (new disbursements and defaults) are blocked with `ContractPaused`
//!   (`PoolError` has no spare variant for a dedicated code). Repayments,
//!   deposits and withdrawals are never blocked by it.
//!
//! A future upgrade puts its own per-entry transformation in
//! [`transform_entry`]. The one shipped here only re-writes the loan record
//! unchanged, which exercises the read/write path without altering any data.

use crate::errors::{MigrationError, PoolError};
use crate::events::emit_event;
use crate::types::{DataKey, LoanRecord, PoolExtKey};
use crate::{LendingPoolContract, LendingPoolContractArgs, LendingPoolContractClient};
use soroban_sdk::{contractimpl, contracttype, symbol_short, BytesN, Env};

/// Most entries a single `migration_step` call may process. Each entry reads
/// and writes one persistent record, so the cap keeps a step inside Soroban's
/// per-transaction resource limits whatever batch size the admin asks for.
pub(crate) const MAX_MIGRATION_BATCH_SIZE: u32 = 100;

#[contracttype]
#[derive(Clone)]
pub enum MigrationKey {
    /// Progress of the current (or most recent) migration.
    State,
}

/// Progress of a batched migration.
#[contracttype]
#[derive(Clone, Debug, PartialEq)]
pub struct MigrationStatus {
    /// Whether a migration is running. `false` means none was started or the
    /// last one finished.
    pub in_progress: bool,
    /// Index of the next entry to process.
    pub cursor: u32,
    /// Number of entries the migration covers, fixed when it started.
    pub total: u32,
    /// Entries processed per `migration_step` call.
    pub batch_size: u32,
}

fn read_state(env: &Env) -> MigrationStatus {
    env.storage()
        .instance()
        .get(&MigrationKey::State)
        .unwrap_or(MigrationStatus {
            in_progress: false,
            cursor: 0,
            total: 0,
            batch_size: 0,
        })
}

fn write_state(env: &Env, state: &MigrationStatus) {
    env.storage().instance().set(&MigrationKey::State, state);
}

/// Whether no migration is running.
pub(crate) fn is_complete(env: &Env) -> bool {
    !read_state(env).in_progress
}

/// Rejects the call while a migration is running. Put at the top of every
/// function that reads data the migration is rewriting.
pub(crate) fn require_complete(env: &Env) -> Result<(), PoolError> {
    if is_complete(env) {
        Ok(())
    } else {
        Err(PoolError::ContractPaused)
    }
}

/// The per-entry transformation. Replace the body for an upgrade that needs
/// to rewrite stored data.
fn transform_entry(env: &Env, loan_id: &BytesN<32>) {
    let key = DataKey::Loan(loan_id.clone());
    if let Some(loan) = env.storage().persistent().get::<DataKey, LoanRecord>(&key) {
        env.storage().persistent().set(&key, &loan);
    }
}

fn finish(env: &Env, state: &MigrationStatus) {
    emit_event(env, 1, (symbol_short!("mig_done"),), (state.total,));
}

#[contractimpl]
impl LendingPoolContract {
    /// Start a batched migration over every loan in the loan index, processing
    /// `batch_size` entries per `migration_step` call (`1..=100`). Admin-only.
    ///
    /// Dependent functions are blocked from now until the migration reports
    /// complete. A pool with no loans completes immediately.
    pub fn start_batched_migration(
        env: Env,
        batch_size: u32,
    ) -> Result<MigrationStatus, MigrationError> {
        let config = Self::read_config(&env).map_err(|_| MigrationError::NotInitialized)?;
        Self::authorize_admin_action(&env, &config.admin, "start_batched_migration");
        if batch_size == 0 || batch_size > MAX_MIGRATION_BATCH_SIZE {
            return Err(MigrationError::InvalidBatchSize);
        }
        if read_state(&env).in_progress {
            return Err(MigrationError::AlreadyInProgress);
        }

        let total: u32 = env
            .storage()
            .persistent()
            .get(&PoolExtKey::LoanIndexLen)
            .unwrap_or(0);
        let state = MigrationStatus {
            in_progress: total > 0,
            cursor: 0,
            total,
            batch_size,
        };
        write_state(&env, &state);
        emit_event(&env, 1, (symbol_short!("mig_start"),), (total, batch_size));
        if !state.in_progress {
            finish(&env, &state);
        }
        Ok(state)
    }

    /// Process the next batch of a running migration and return its progress.
    /// Callable by anyone, repeatedly, until `in_progress` is `false`.
    ///
    /// Resumes from the stored cursor, so concurrent or repeated callers never
    /// process an entry twice and no single caller has to finish the job.
    pub fn migration_step(env: Env) -> Result<MigrationStatus, MigrationError> {
        let mut state = read_state(&env);
        if !state.in_progress {
            return Err(MigrationError::NotInProgress);
        }

        let end = state
            .cursor
            .saturating_add(state.batch_size.min(MAX_MIGRATION_BATCH_SIZE))
            .min(state.total);
        for index in state.cursor..end {
            let loan_id: Option<BytesN<32>> = env
                .storage()
                .persistent()
                .get(&PoolExtKey::LoanIndexEntry(index));
            if let Some(loan_id) = loan_id {
                transform_entry(&env, &loan_id);
            }
        }

        state.cursor = end;
        if state.cursor >= state.total {
            state.in_progress = false;
        }
        write_state(&env, &state);
        env.storage().instance().extend_ttl(
            crate::INSTANCE_LIFETIME_THRESHOLD,
            crate::INSTANCE_BUMP_AMOUNT,
        );
        emit_event(&env, 1, (symbol_short!("mig_step"),), (state.cursor, state.total));
        if !state.in_progress {
            finish(&env, &state);
        }
        Ok(state)
    }

    /// Progress of the current or most recent batched migration.
    pub fn get_migration_status(env: Env) -> MigrationStatus {
        read_state(&env)
    }

    /// Whether no batched migration is running, i.e. functions that depend on
    /// migrated data are usable.
    pub fn is_migration_complete(env: Env) -> bool {
        is_complete(&env)
    }
}
