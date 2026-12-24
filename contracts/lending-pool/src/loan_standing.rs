// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

//! Shared "is this loan current?" checks.
//!
//! A loan is *current* when it is active (`Approved`) and its repayment
//! schedule has no missed installments and is not past its grace deadline.
//! Loan bundling (#1146) uses this to reject stale loans from a bundle, and
//! credit-line redraws (#1147) use it to make sure the borrower is not
//! delinquent on any other loan.
//!
//! Redraws need every loan a borrower holds, so each new loan is also
//! recorded in a per-borrower index at creation.

use crate::types::{DataKey, LoanRecord, LoanStatus, RepaymentSchedule};
use crate::LendingPoolContract;
use soroban_sdk::{contracttype, Address, BytesN, Env, Vec};

#[contracttype]
#[derive(Clone)]
pub enum LoanStandingKey {
    /// Ids of every loan created for a borrower that has not yet been pruned
    /// as closed.
    BorrowerLoanIds(Address),
}

fn read_ids(env: &Env, borrower: &Address) -> Vec<BytesN<32>> {
    env.storage()
        .persistent()
        .get(&LoanStandingKey::BorrowerLoanIds(borrower.clone()))
        .unwrap_or_else(|| Vec::new(env))
}

fn write_ids(env: &Env, borrower: &Address, ids: &Vec<BytesN<32>>) {
    let key = LoanStandingKey::BorrowerLoanIds(borrower.clone());
    if ids.is_empty() {
        env.storage().persistent().remove(&key);
    } else {
        env.storage().persistent().set(&key, ids);
    }
}

/// Record `loan_id` against `borrower`. Called once per loan at creation.
pub(crate) fn index_borrower_loan(env: &Env, borrower: &Address, loan_id: &BytesN<32>) {
    let mut ids = read_ids(env, borrower);
    if !ids.contains(loan_id) {
        ids.push_back(loan_id.clone());
        write_ids(env, borrower, &ids);
    }
}

/// Whether `loan` is active and up to date on its repayment schedule.
pub(crate) fn is_loan_current(env: &Env, loan_id: &BytesN<32>, loan: &LoanRecord) -> bool {
    if loan.status != LoanStatus::Approved {
        return false;
    }
    let schedule: Option<RepaymentSchedule> = env
        .storage()
        .persistent()
        .get(&DataKey::LoanSchedule(loan_id.clone()));
    match schedule {
        Some(sched) => {
            let deadline = sched
                .next_due_ledger
                .saturating_add(LendingPoolContract::grace_period_ledgers(env));
            sched.payments_missed == 0 && env.ledger().sequence() <= deadline
        }
        None => true,
    }
}

/// Whether `borrower` is delinquent on any indexed loan: a defaulted loan,
/// or an active loan that is not current. Closed loans (repaid, cancelled,
/// rejected) are pruned from the index while it is scanned.
pub(crate) fn borrower_is_delinquent(env: &Env, borrower: &Address) -> bool {
    let ids = read_ids(env, borrower);
    let mut kept: Vec<BytesN<32>> = Vec::new(env);
    let mut delinquent = false;
    for loan_id in ids.iter() {
        let Ok(loan) = LendingPoolContract::read_loan(env, &loan_id) else {
            continue;
        };
        // A loan assumed by someone else no longer counts against this borrower.
        if loan.borrower != *borrower {
            continue;
        }
        match loan.status {
            LoanStatus::Repaid | LoanStatus::Cancelled | LoanStatus::Rejected => continue,
            LoanStatus::Defaulted => delinquent = true,
            LoanStatus::Approved => {
                if !is_loan_current(env, &loan_id, &loan) {
                    delinquent = true;
                }
            }
            LoanStatus::Requested => {}
        }
        kept.push_back(loan_id);
    }
    if kept.len() != ids.len() {
        write_ids(env, borrower, &kept);
    }
    delinquent
}
