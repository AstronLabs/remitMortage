// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

//! Co-borrower with joint liability on a single loan (#1149).
//!
//! A loan may name an optional second borrower at origination. Such a loan:
//!
//! * does not fund until **both** addresses have accepted its terms with
//!   `accept_loan_terms` (approval, which precedes every disbursement, is
//!   refused until then);
//! * accepts a repayment from either address, applied exactly like a
//!   repayment from the primary borrower (`repay` takes whichever address
//!   authorizes the transfer, so no separate path exists);
//! * is jointly liable: delinquency is tracked on the one shared repayment
//!   schedule, and on default the co-borrower's escrowed collateral is seized
//!   alongside the primary borrower's.
//!
//! Loans without a co-borrower are untouched by every rule here.

use crate::errors::PoolError;
use crate::events::emit_event;
use crate::types::{LoanStatus, PauseGroup};
use crate::{LendingPoolContract, LendingPoolContractArgs, LendingPoolContractClient};
use crate::{DEFAULT_DURATION_MONTHS, INSTANCE_BUMP_AMOUNT, INSTANCE_LIFETIME_THRESHOLD};
use soroban_sdk::{contractimpl, contracttype, Address, BytesN, Env, IntoVal, Symbol};

#[contracttype]
#[derive(Clone)]
pub enum CoBorrowerKey {
    /// The co-borrower named on a loan. Absent for single-borrower loans.
    CoBorrower(BytesN<32>),
    /// Whether an address has accepted a co-borrower loan's terms.
    Accepted(BytesN<32>, Address),
}

fn read_co_borrower(env: &Env, loan_id: &BytesN<32>) -> Option<Address> {
    env.storage()
        .persistent()
        .get(&CoBorrowerKey::CoBorrower(loan_id.clone()))
}

fn has_accepted(env: &Env, loan_id: &BytesN<32>, who: &Address) -> bool {
    env.storage()
        .persistent()
        .get(&CoBorrowerKey::Accepted(loan_id.clone(), who.clone()))
        .unwrap_or(false)
}

/// Refuse to fund a co-borrower loan until both addresses accepted its terms.
/// A no-op for loans without a co-borrower.
pub(crate) fn require_all_accepted(
    env: &Env,
    loan_id: &BytesN<32>,
    borrower: &Address,
) -> Result<(), PoolError> {
    if let Some(co_borrower) = read_co_borrower(env, loan_id) {
        if !has_accepted(env, loan_id, borrower) || !has_accepted(env, loan_id, &co_borrower) {
            return Err(PoolError::InvalidLoanState);
        }
    }
    Ok(())
}

/// Seize the co-borrower's collateral when the loan defaults and return the
/// amount recovered. Zero for single-borrower loans, and for a co-borrower
/// the escrow holds nothing for: that must never block the default itself.
pub(crate) fn seize_co_borrower_collateral(
    env: &Env,
    escrow: &Address,
    loan_id: &BytesN<32>,
) -> i128 {
    let co_borrower = match read_co_borrower(env, loan_id) {
        Some(co_borrower) => co_borrower,
        None => return 0,
    };
    let seized = match env.try_invoke_contract::<i128, soroban_sdk::Error>(
        escrow,
        &Symbol::new(env, "seize_collateral"),
        soroban_sdk::vec![
            env,
            co_borrower.clone().into_val(env),
            env.current_contract_address().into_val(env)
        ],
    ) {
        Ok(Ok(amount)) if amount > 0 => amount,
        _ => 0,
    };
    emit_event(
        env,
        1,
        (Symbol::new(env, "co_borrower_default"), loan_id.clone()),
        (co_borrower, seized),
    );
    seized
}

#[contractimpl]
impl LendingPoolContract {
    /// Request a loan jointly with a co-borrower.
    ///
    /// Behaves like `request_loan`, and additionally names `co_borrower`,
    /// who must differ from `borrower`. The loan cannot be approved, and so
    /// cannot fund, until both addresses call `accept_loan_terms`.
    pub fn request_loan_with_co_borrower(
        env: Env,
        borrower: Address,
        co_borrower: Address,
        loan_id: BytesN<32>,
        principal: i128,
    ) -> Result<(), PoolError> {
        Self::check_function_not_paused(&env, PauseGroup::LoanRequests)?;
        Self::check_whitelist(&env, &borrower)?;
        Self::check_whitelist(&env, &co_borrower)?;
        borrower.require_auth();
        if co_borrower == borrower {
            return Err(PoolError::InvalidAmount);
        }
        Self::do_request_loan(
            &env,
            borrower.clone(),
            loan_id.clone(),
            principal,
            None,
            DEFAULT_DURATION_MONTHS,
        )?;
        env.storage()
            .persistent()
            .set(&CoBorrowerKey::CoBorrower(loan_id.clone()), &co_borrower);
        env.storage()
            .instance()
            .extend_ttl(INSTANCE_LIFETIME_THRESHOLD, INSTANCE_BUMP_AMOUNT);
        emit_event(
            &env,
            1,
            (Symbol::new(&env, "co_borrower_set"), loan_id),
            (borrower, co_borrower),
        );
        Ok(())
    }

    /// Accept the terms of a co-borrower loan. Called once by the borrower
    /// and once by the co-borrower while the loan is still `Requested`;
    /// repeating an acceptance changes nothing.
    pub fn accept_loan_terms(
        env: Env,
        signer: Address,
        loan_id: BytesN<32>,
    ) -> Result<(), PoolError> {
        Self::check_not_paused(&env)?;
        signer.require_auth();
        let loan = Self::read_loan(&env, &loan_id)?;
        let co_borrower = read_co_borrower(&env, &loan_id).ok_or(PoolError::InvalidLoanState)?;
        if loan.status != LoanStatus::Requested {
            return Err(PoolError::InvalidLoanState);
        }
        if signer != loan.borrower && signer != co_borrower {
            return Err(PoolError::Unauthorized);
        }
        env.storage()
            .persistent()
            .set(&CoBorrowerKey::Accepted(loan_id.clone(), signer.clone()), &true);
        let fully_accepted = has_accepted(&env, &loan_id, &loan.borrower)
            && has_accepted(&env, &loan_id, &co_borrower);
        emit_event(
            &env,
            1,
            (Symbol::new(&env, "terms_accepted"), loan_id),
            (signer, fully_accepted),
        );
        Ok(())
    }

    /// The co-borrower named on a loan, or `None` for a single-borrower loan.
    pub fn get_co_borrower(env: Env, loan_id: BytesN<32>) -> Option<Address> {
        read_co_borrower(&env, &loan_id)
    }

    /// Whether `who` has accepted the terms of a co-borrower loan.
    pub fn has_accepted_loan_terms(env: Env, loan_id: BytesN<32>, who: Address) -> bool {
        has_accepted(&env, &loan_id, &who)
    }
}
