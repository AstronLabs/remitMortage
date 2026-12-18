// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

//! Combined lifetime cap on grace-type accommodations per loan (#1173).
//!
//! The loan's accommodations that relieve the borrower of the normal payment
//! schedule — a borrower-requested maturity extension (`request_extension`)
//! and the one-time admin-approved hardship term extension
//! (`apply_hardship_term_extension`) — each carry their own limit. Those
//! limits are independent, so nothing stopped a loan from accumulating the sum
//! of them. This module adds one admin-set cap on the *combined* number of
//! such accommodations a loan may use over its whole life, checked before
//! either kind is approved.
//!
//! A cap of `0` (the default) disables the combined limit, so existing
//! deployments behave exactly as before until an admin opts in.

use crate::errors::PoolError;
use crate::events::emit_event;
use crate::{LendingPoolContract, LendingPoolContractArgs, LendingPoolContractClient};
use soroban_sdk::{contractimpl, contracttype, BytesN, Env, Symbol};

#[contracttype]
#[derive(Clone)]
pub enum GraceCapKey {
    /// Maximum combined accommodations a single loan may use. Absent or zero
    /// disables the combined cap.
    LifetimeCap,
    /// Combined accommodations a loan has used so far, across both mechanisms.
    LoanGraceCount(BytesN<32>),
}

impl LendingPoolContract {
    /// Fails with `ExtensionCapExceeded` when granting one more accommodation
    /// to `loan_id` would pass the combined lifetime cap; otherwise counts it.
    ///
    /// Callers run this *after* their own per-mechanism checks, so a
    /// mechanism's own limit is reported first when both would reject, and
    /// *before* any state change or fee transfer, so a rejection costs nothing.
    pub(crate) fn consume_grace_allowance(
        env: &Env,
        loan_id: &BytesN<32>,
    ) -> Result<(), PoolError> {
        let used = Self::read_grace_used(env, loan_id);
        let cap = Self::read_grace_lifetime_cap(env);
        if cap > 0 && used >= cap {
            return Err(PoolError::ExtensionCapExceeded);
        }
        env.storage()
            .persistent()
            .set(&GraceCapKey::LoanGraceCount(loan_id.clone()), &(used + 1));
        Ok(())
    }

    fn read_grace_used(env: &Env, loan_id: &BytesN<32>) -> u32 {
        env.storage()
            .persistent()
            .get(&GraceCapKey::LoanGraceCount(loan_id.clone()))
            .unwrap_or(0u32)
    }

    fn read_grace_lifetime_cap(env: &Env) -> u32 {
        env.storage()
            .instance()
            .get(&GraceCapKey::LifetimeCap)
            .unwrap_or(0u32)
    }
}

#[contractimpl]
impl LendingPoolContract {
    /// Set the combined lifetime cap on payment-relief accommodations per
    /// loan. Admin-only. `0` disables the combined cap.
    pub fn set_grace_lifetime_cap(env: Env, cap: u32) -> Result<(), PoolError> {
        let config = Self::read_config(&env)?;
        Self::authorize_admin_action(&env, &config.admin, "set_grace_lifetime_cap");
        env.storage().instance().set(&GraceCapKey::LifetimeCap, &cap);
        emit_event(&env, 1, (Symbol::new(&env, "grace_cap"),), cap);
        Ok(())
    }

    /// The combined lifetime cap per loan; `0` means no combined cap.
    pub fn get_grace_lifetime_cap(env: Env) -> u32 {
        Self::read_grace_lifetime_cap(&env)
    }

    /// Combined accommodations `loan_id` has used so far, across both
    /// mechanisms.
    pub fn get_loan_grace_count(env: Env, loan_id: BytesN<32>) -> u32 {
        Self::read_grace_used(&env, &loan_id)
    }
}
