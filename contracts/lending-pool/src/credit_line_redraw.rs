// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

//! Redrawing a repaid revolving credit line without re-underwriting (#1147).
//!
//! The admin gives a credit line a term (counted in ledgers from when the
//! line was opened). Until the term ends, `redraw_credit` lets the borrower
//! draw again up to the line's original approved limit, reusing the line's
//! existing approval instead of running origination a second time. The only
//! fresh check is that the borrower is not delinquent on any other loan.
//!
//! A line that has never been given a term has no end date.

use crate::errors::PoolError;
use crate::events::emit_event;
use crate::loan_standing::borrower_is_delinquent;
use crate::{LendingPoolContract, LendingPoolContractArgs, LendingPoolContractClient};
use soroban_sdk::{contractimpl, contracttype, Address, Env, Symbol};

#[contracttype]
#[derive(Clone)]
pub enum CreditLineTermKey {
    /// Last ledger on which a borrower's credit line can be drawn against.
    CreditLineMaturity(Address),
}

fn read_maturity(env: &Env, borrower: &Address) -> Option<u32> {
    env.storage()
        .persistent()
        .get(&CreditLineTermKey::CreditLineMaturity(borrower.clone()))
}

#[contractimpl]
impl LendingPoolContract {
    /// Set the term of `borrower`'s credit line to `term_ledgers` ledgers
    /// from when the line was opened. Admin-only.
    pub fn set_credit_line_term(
        env: Env,
        borrower: Address,
        term_ledgers: u32,
    ) -> Result<(), PoolError> {
        let config = Self::read_config(&env)?;
        Self::authorize_admin_action(&env, &config.admin, "set_credit_line_term");
        if term_ledgers == 0 {
            return Err(PoolError::InvalidAmount);
        }
        let line = Self::read_credit_line(&env, &borrower).ok_or(PoolError::CreditLineNotFound)?;
        let maturity = line.opened_ledger.saturating_add(term_ledgers);
        env.storage().persistent().set(
            &CreditLineTermKey::CreditLineMaturity(borrower.clone()),
            &maturity,
        );
        emit_event(
            &env,
            1,
            (Symbol::new(&env, "credit_term_set"),),
            (borrower, maturity),
        );
        Ok(())
    }

    /// Last ledger on which `borrower`'s credit line can be drawn against,
    /// if a term has been set.
    pub fn get_credit_line_maturity(env: Env, borrower: Address) -> Option<u32> {
        read_maturity(&env, &borrower)
    }

    /// Draw `amount` again against a credit line, reusing its existing
    /// approval rather than re-underwriting the borrower.
    ///
    /// # Errors
    /// * `CreditLineNotFound` — the borrower has no credit line.
    /// * `LoanNotActive` — the line's term has ended.
    /// * `LoanNotGoodStanding` — the borrower is delinquent on another loan.
    /// * `CreditLimitExceeded` — the draw would exceed the approved limit.
    /// * `InsufficientLiquidity` — the pool cannot fund the draw.
    pub fn redraw_credit(env: Env, borrower: Address, amount: i128) -> Result<(), PoolError> {
        Self::check_not_paused(&env)?;
        Self::validate_positive_amount(amount)?;
        borrower.require_auth();

        Self::read_credit_line(&env, &borrower).ok_or(PoolError::CreditLineNotFound)?;
        if let Some(maturity) = read_maturity(&env, &borrower) {
            if env.ledger().sequence() > maturity {
                return Err(PoolError::LoanNotActive);
            }
        }
        if borrower_is_delinquent(&env, &borrower) {
            return Err(PoolError::LoanNotGoodStanding);
        }

        Self::apply_credit_draw(&env, &borrower, amount)?;
        emit_event(
            &env,
            1,
            (Symbol::new(&env, "credit_redrawn"),),
            (borrower, amount),
        );
        Ok(())
    }
}
