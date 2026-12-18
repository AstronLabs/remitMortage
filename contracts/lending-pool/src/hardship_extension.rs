// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

//! A one-time admin-approved term extension for verified hardship (#1084).
//!
//! Unlike the existing `request_extension` (which pushes the next due date
//! out, repeatable up to a cap), this restructures the schedule itself: the
//! monthly amount is recomputed from the loan's *current* outstanding
//! balance over the new remaining term, not reset to the original
//! principal. Exactly one of these per loan, ever — tracked on the loan via
//! its own key, separate from `LoanExtensionCount`.

use crate::errors::PoolError;
use crate::events::emit_event;
use crate::types::{DataKey, LoanStatus, RepaymentSchedule};
use crate::{LendingPoolContract, LendingPoolContractArgs, LendingPoolContractClient};
use soroban_sdk::{contractimpl, contracttype, BytesN, Env, Symbol};

#[contracttype]
#[derive(Clone)]
pub enum HardshipExtensionKey {
    /// Whether a loan has already received its one hardship term extension.
    Used(BytesN<32>),
    /// Loans an admin has approved for hardship, bypassing the
    /// good-standing check for this extension only.
    HardshipApproved(BytesN<32>),
}

#[contractimpl]
impl LendingPoolContract {
    /// Mark `loan_id` as an approved hardship case. Admin-only. Does not by
    /// itself change the schedule or status — it only lets
    /// `apply_hardship_term_extension` proceed on a loan that is not
    /// currently in good standing.
    pub fn approve_hardship(env: Env, loan_id: BytesN<32>) -> Result<(), PoolError> {
        let config = Self::read_config(&env)?;
        Self::authorize_admin_action(&env, &config.admin, "approve_hardship");
        env.storage()
            .persistent()
            .set(&HardshipExtensionKey::HardshipApproved(loan_id.clone()), &true);
        emit_event(&env, 1, (Symbol::new(&env, "hardship_appr"), loan_id), ());
        Ok(())
    }

    /// Whether `loan_id` has been approved for hardship.
    pub fn is_hardship_approved(env: Env, loan_id: BytesN<32>) -> bool {
        env.storage()
            .persistent()
            .get(&HardshipExtensionKey::HardshipApproved(loan_id))
            .unwrap_or(false)
    }

    /// Extend `loan_id`'s remaining term by `additional_months`, recomputing
    /// the monthly installment from its current outstanding balance over the
    /// new remaining term. Admin-only; applies at most once per loan.
    pub fn apply_hardship_term_extension(
        env: Env,
        loan_id: BytesN<32>,
        additional_months: u32,
    ) -> Result<(), PoolError> {
        let config = Self::read_config(&env)?;
        Self::authorize_admin_action(&env, &config.admin, "apply_hardship_term_extension");

        if additional_months == 0 {
            return Err(PoolError::InvalidAmount);
        }

        let loan = Self::read_loan(&env, &loan_id)?;
        if loan.status != LoanStatus::Approved {
            return Err(PoolError::LoanNotActive);
        }

        if env
            .storage()
            .persistent()
            .get(&HardshipExtensionKey::Used(loan_id.clone()))
            .unwrap_or(false)
        {
            return Err(PoolError::ExtensionCapExceeded);
        }

        let schedule_key = DataKey::LoanSchedule(loan_id.clone());
        let schedule: RepaymentSchedule = env
            .storage()
            .persistent()
            .get(&schedule_key)
            .ok_or(PoolError::InvalidLoanState)?;

        let hardship_approved = Self::is_hardship_approved(env.clone(), loan_id.clone());
        let good_standing = schedule.payments_missed == 0;
        if !good_standing && !hardship_approved {
            return Err(PoolError::LoanNotGoodStanding);
        }

        // Combined lifetime cap across every grace-type accommodation (#1173),
        // checked after this mechanism's own once-per-loan limit.
        Self::consume_grace_allowance(&env, &loan_id)?;

        // Remaining months on the schedule as it stands today.
        let remaining_months = schedule
            .duration_months
            .saturating_sub(schedule.payments_made)
            .max(1);
        let new_remaining_months = remaining_months + additional_months;

        // Recomputed from the loan's current outstanding balance, never from
        // the original principal — that is the whole point of a
        // restructuring rather than a fresh loan.
        let new_monthly_amount = loan.outstanding_debt / new_remaining_months as i128;

        let new_schedule = RepaymentSchedule {
            monthly_amount: new_monthly_amount,
            duration_months: schedule.payments_made + new_remaining_months,
            next_due_ledger: schedule.next_due_ledger,
            payments_made: schedule.payments_made,
            payments_missed: 0,
        };
        env.storage().persistent().set(&schedule_key, &new_schedule);
        env.storage()
            .persistent()
            .set(&HardshipExtensionKey::Used(loan_id.clone()), &true);

        emit_event(
            &env,
            1,
            (Symbol::new(&env, "hardship_ext"), loan_id),
            (additional_months, new_monthly_amount),
        );
        Ok(())
    }

    /// Whether `loan_id` has already used its one hardship term extension.
    pub fn hardship_extension_used(env: Env, loan_id: BytesN<32>) -> bool {
        env.storage()
            .persistent()
            .get(&HardshipExtensionKey::Used(loan_id))
            .unwrap_or(false)
    }
}
