// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

//! Bundling several loans into one transferable position (#1146).
//!
//! Each loan's assignment rights (the right to its repayments when it is
//! sold on) are held by an *assignee*. The admin makes the first assignment;
//! after that the assignee can transfer a loan on its own, or group several
//! of its loans into a bundle with a single id and transfer them together.
//!
//! A bundle may only contain loans that are all current and all held by the
//! same assignee. While a loan sits in a bundle it can only move with the
//! bundle, so a bundle transfer never leaves a contained loan behind.

use crate::errors::PoolError;
use crate::events::emit_event;
use crate::loan_standing::is_loan_current;
use crate::{LendingPoolContract, LendingPoolContractArgs, LendingPoolContractClient};
use soroban_sdk::{contractimpl, contracttype, Address, BytesN, Env, Symbol, Vec};

/// Upper bound on loans in one bundle, so a bundle transfer stays within a
/// single transaction's resource budget.
pub const MAX_BUNDLE_LOANS: u32 = 50;

#[contracttype]
#[derive(Clone)]
pub enum LoanBundleKey {
    /// The current holder of a loan's assignment rights.
    LoanAssignee(BytesN<32>),
    /// The bundle a loan currently belongs to.
    LoanInBundle(BytesN<32>),
    /// A bundle record, keyed by its id.
    Bundle(u64),
    /// Id the next bundle will get.
    NextBundleId,
}

#[contracttype]
#[derive(Clone, Debug, PartialEq)]
pub struct LoanBundle {
    pub id: u64,
    /// Holder of the assignment rights to every contained loan.
    pub owner: Address,
    pub loan_ids: Vec<BytesN<32>>,
}

fn read_assignee(env: &Env, loan_id: &BytesN<32>) -> Option<Address> {
    env.storage()
        .persistent()
        .get(&LoanBundleKey::LoanAssignee(loan_id.clone()))
}

fn write_assignee(env: &Env, loan_id: &BytesN<32>, assignee: &Address) {
    env.storage()
        .persistent()
        .set(&LoanBundleKey::LoanAssignee(loan_id.clone()), assignee);
}

fn bundle_of(env: &Env, loan_id: &BytesN<32>) -> Option<u64> {
    env.storage()
        .persistent()
        .get(&LoanBundleKey::LoanInBundle(loan_id.clone()))
}

fn read_bundle(env: &Env, bundle_id: u64) -> Result<LoanBundle, PoolError> {
    env.storage()
        .persistent()
        .get(&LoanBundleKey::Bundle(bundle_id))
        .ok_or(PoolError::LoanNotFound)
}

#[contractimpl]
impl LendingPoolContract {
    /// Assign a loan's assignment rights to `assignee`. Admin-only; used for
    /// the first sale of a loan. Rejected while the loan is in a bundle.
    pub fn assign_loan(env: Env, loan_id: BytesN<32>, assignee: Address) -> Result<(), PoolError> {
        let config = Self::read_config(&env)?;
        Self::authorize_admin_action(&env, &config.admin, "assign_loan");
        Self::read_loan(&env, &loan_id)?;
        if bundle_of(&env, &loan_id).is_some() {
            return Err(PoolError::InvalidLoanState);
        }
        write_assignee(&env, &loan_id, &assignee);
        emit_event(
            &env,
            1,
            (Symbol::new(&env, "loan_assigned"), loan_id),
            assignee,
        );
        Ok(())
    }

    /// Transfer a single loan's assignment rights from `from` to `to`.
    /// Rejected while the loan is in a bundle: it moves with the bundle.
    pub fn transfer_loan_assignment(
        env: Env,
        loan_id: BytesN<32>,
        from: Address,
        to: Address,
    ) -> Result<(), PoolError> {
        from.require_auth();
        if read_assignee(&env, &loan_id) != Some(from.clone()) {
            return Err(PoolError::Unauthorized);
        }
        if bundle_of(&env, &loan_id).is_some() {
            return Err(PoolError::InvalidLoanState);
        }
        write_assignee(&env, &loan_id, &to);
        emit_event(
            &env,
            1,
            (Symbol::new(&env, "loan_assign_xfer"), loan_id),
            (from, to),
        );
        Ok(())
    }

    /// The current holder of a loan's assignment rights, if it has been assigned.
    pub fn get_loan_assignee(env: Env, loan_id: BytesN<32>) -> Option<Address> {
        read_assignee(&env, &loan_id)
    }

    /// Bundle `loan_ids`, all held by `owner`, into one position and return
    /// its id.
    ///
    /// # Errors
    /// * `InvalidAmount` — the list is empty, too long, or repeats a loan.
    /// * `LoanNotFound` — a loan does not exist.
    /// * `Unauthorized` — a loan is not held by `owner`.
    /// * `InvalidLoanState` — a loan is already in another bundle.
    /// * `LoanNotGoodStanding` — a loan is not current.
    pub fn create_loan_bundle(
        env: Env,
        owner: Address,
        loan_ids: Vec<BytesN<32>>,
    ) -> Result<u64, PoolError> {
        owner.require_auth();
        if loan_ids.is_empty() || loan_ids.len() > MAX_BUNDLE_LOANS {
            return Err(PoolError::InvalidAmount);
        }

        let mut seen: Vec<BytesN<32>> = Vec::new(&env);
        for loan_id in loan_ids.iter() {
            if seen.contains(&loan_id) {
                return Err(PoolError::InvalidAmount);
            }
            seen.push_back(loan_id.clone());

            let loan = Self::read_loan(&env, &loan_id)?;
            if read_assignee(&env, &loan_id) != Some(owner.clone()) {
                return Err(PoolError::Unauthorized);
            }
            if bundle_of(&env, &loan_id).is_some() {
                return Err(PoolError::InvalidLoanState);
            }
            if !is_loan_current(&env, &loan_id, &loan) {
                return Err(PoolError::LoanNotGoodStanding);
            }
        }

        let id: u64 = env
            .storage()
            .instance()
            .get(&LoanBundleKey::NextBundleId)
            .unwrap_or(1);
        env.storage()
            .instance()
            .set(&LoanBundleKey::NextBundleId, &(id + 1));

        for loan_id in loan_ids.iter() {
            env.storage()
                .persistent()
                .set(&LoanBundleKey::LoanInBundle(loan_id), &id);
        }
        let bundle = LoanBundle {
            id,
            owner: owner.clone(),
            loan_ids: loan_ids.clone(),
        };
        env.storage()
            .persistent()
            .set(&LoanBundleKey::Bundle(id), &bundle);

        emit_event(
            &env,
            1,
            (Symbol::new(&env, "bundle_created"), id),
            (owner, loan_ids.len()),
        );
        Ok(id)
    }

    /// Transfer a bundle from `from` to `to`, moving the assignment rights
    /// of every contained loan together.
    pub fn transfer_loan_bundle(
        env: Env,
        bundle_id: u64,
        from: Address,
        to: Address,
    ) -> Result<(), PoolError> {
        from.require_auth();
        let mut bundle = read_bundle(&env, bundle_id)?;
        if bundle.owner != from {
            return Err(PoolError::Unauthorized);
        }
        for loan_id in bundle.loan_ids.iter() {
            write_assignee(&env, &loan_id, &to);
        }
        bundle.owner = to.clone();
        env.storage()
            .persistent()
            .set(&LoanBundleKey::Bundle(bundle_id), &bundle);

        emit_event(
            &env,
            1,
            (Symbol::new(&env, "bundle_xfer"), bundle_id),
            (from, to),
        );
        Ok(())
    }

    /// Dissolve a bundle, leaving each loan with `owner` and individually
    /// transferable again.
    pub fn dissolve_loan_bundle(env: Env, bundle_id: u64, owner: Address) -> Result<(), PoolError> {
        owner.require_auth();
        let bundle = read_bundle(&env, bundle_id)?;
        if bundle.owner != owner {
            return Err(PoolError::Unauthorized);
        }
        for loan_id in bundle.loan_ids.iter() {
            env.storage()
                .persistent()
                .remove(&LoanBundleKey::LoanInBundle(loan_id));
        }
        env.storage()
            .persistent()
            .remove(&LoanBundleKey::Bundle(bundle_id));

        emit_event(
            &env,
            1,
            (Symbol::new(&env, "bundle_dissolved"), bundle_id),
            owner,
        );
        Ok(())
    }

    /// A bundle record, if it exists.
    pub fn get_loan_bundle(env: Env, bundle_id: u64) -> Option<LoanBundle> {
        env.storage()
            .persistent()
            .get(&LoanBundleKey::Bundle(bundle_id))
    }

    /// The bundle a loan currently belongs to, if any.
    pub fn get_loan_bundle_id(env: Env, loan_id: BytesN<32>) -> Option<u64> {
        bundle_of(&env, &loan_id)
    }
}
