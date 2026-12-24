// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

//! Rate-tier promotion after a streak of on-time payments (#1148).
//!
//! Every scheduled installment paid in full by its grace deadline extends
//! the borrower's on-time streak; a late installment resets it. When the
//! streak reaches the admin-configured threshold the borrower moves up one
//! level on the admin-configured tier ladder and the streak starts over.
//!
//! A promotion only ever lowers a rate and only from that point on: interest
//! up to the promoting payment has already been accrued at the old rate. A
//! late payment never takes away an earned level; only the explicit
//! `demote_rate_tier` admin action does.

use crate::errors::PoolError;
use crate::events::emit_event;
use crate::types::LoanRecord;
use crate::{LendingPoolContract, LendingPoolContractArgs, LendingPoolContractClient};
use soroban_sdk::{contractimpl, contracttype, Address, BytesN, Env, Symbol, Vec};

#[contracttype]
#[derive(Clone)]
pub enum RateTierKey {
    /// Rates in bps for tier levels 1, 2, ..., each lower than the last.
    TierLadder,
    /// On-time installments in a row needed for the next promotion.
    TierStreakThreshold,
    /// The tier level a borrower has earned (0 = none).
    BorrowerTierLevel(Address),
    /// A borrower's current run of on-time installments.
    OnTimeStreak(Address),
}

fn ladder(env: &Env) -> Vec<u32> {
    env.storage()
        .instance()
        .get(&RateTierKey::TierLadder)
        .unwrap_or_else(|| Vec::new(env))
}

fn threshold(env: &Env) -> u32 {
    env.storage()
        .instance()
        .get(&RateTierKey::TierStreakThreshold)
        .unwrap_or(0)
}

fn level(env: &Env, borrower: &Address) -> u32 {
    env.storage()
        .persistent()
        .get(&RateTierKey::BorrowerTierLevel(borrower.clone()))
        .unwrap_or(0)
}

fn set_level(env: &Env, borrower: &Address, value: u32) {
    env.storage()
        .persistent()
        .set(&RateTierKey::BorrowerTierLevel(borrower.clone()), &value);
}

fn streak(env: &Env, borrower: &Address) -> u32 {
    env.storage()
        .persistent()
        .get(&RateTierKey::OnTimeStreak(borrower.clone()))
        .unwrap_or(0)
}

fn set_streak(env: &Env, borrower: &Address, value: u32) {
    env.storage()
        .persistent()
        .set(&RateTierKey::OnTimeStreak(borrower.clone()), &value);
}

/// The rate of the tier `borrower` has earned, if any.
pub(crate) fn earned_tier_rate(env: &Env, borrower: &Address) -> Option<u32> {
    match level(env, borrower) {
        0 => None,
        l => ladder(env).get(l - 1),
    }
}

/// Record one scheduled installment on `loan`. Called from repayment after
/// interest has been accrued, so a promotion's rate applies going forward.
pub(crate) fn record_installment(
    env: &Env,
    loan_id: &BytesN<32>,
    loan: &mut LoanRecord,
    on_time: bool,
) {
    let borrower = loan.borrower.clone();
    if !on_time {
        set_streak(env, &borrower, 0);
        emit_event(
            env,
            1,
            (Symbol::new(env, "streak_reset"), borrower),
            loan_id.clone(),
        );
        return;
    }

    let run = streak(env, &borrower).saturating_add(1);
    let needed = threshold(env);
    let tiers = ladder(env);
    let current = level(env, &borrower);
    if needed == 0 || run < needed || current >= tiers.len() {
        set_streak(env, &borrower, run);
        return;
    }

    let promoted = current + 1;
    set_level(env, &borrower, promoted);
    set_streak(env, &borrower, 0);
    let rate = tiers.get(promoted - 1).unwrap_or(loan.interest_rate_bps);
    if rate < loan.interest_rate_bps {
        loan.interest_rate_bps = rate;
    }
    emit_event(
        env,
        1,
        (Symbol::new(env, "rate_tier_up"), borrower),
        (loan_id.clone(), promoted, loan.interest_rate_bps),
    );
}

#[contractimpl]
impl LendingPoolContract {
    /// Configure the tier ladder (rates in bps for levels 1, 2, ..., each
    /// strictly lower than the one before) and the on-time streak needed
    /// for each promotion. An empty ladder disables promotions. Admin-only.
    pub fn set_rate_tier_ladder(
        env: Env,
        rates_bps: Vec<u32>,
        streak_threshold: u32,
    ) -> Result<(), PoolError> {
        let config = Self::read_config(&env)?;
        Self::authorize_admin_action(&env, &config.admin, "set_rate_tier_ladder");
        if !rates_bps.is_empty() && streak_threshold == 0 {
            return Err(PoolError::InvalidAmount);
        }
        let mut previous = u32::MAX;
        for rate in rates_bps.iter() {
            if rate >= previous {
                return Err(PoolError::InvalidAmount);
            }
            previous = rate;
        }
        env.storage()
            .instance()
            .set(&RateTierKey::TierLadder, &rates_bps);
        env.storage()
            .instance()
            .set(&RateTierKey::TierStreakThreshold, &streak_threshold);
        emit_event(
            &env,
            1,
            (Symbol::new(&env, "tier_ladder_set"),),
            (rates_bps.len(), streak_threshold),
        );
        Ok(())
    }

    /// Move `borrower` down one tier level. Admin-only, and the only way a
    /// level is ever lost. Does not reprice existing loans.
    pub fn demote_rate_tier(env: Env, borrower: Address) -> Result<(), PoolError> {
        let config = Self::read_config(&env)?;
        Self::authorize_admin_action(&env, &config.admin, "demote_rate_tier");
        let current = level(&env, &borrower);
        if current == 0 {
            return Err(PoolError::InvalidAmount);
        }
        set_level(&env, &borrower, current - 1);
        emit_event(
            &env,
            1,
            (Symbol::new(&env, "rate_tier_down"), borrower),
            current - 1,
        );
        Ok(())
    }

    /// The configured tier ladder and streak threshold.
    pub fn get_rate_tier_ladder(env: Env) -> (Vec<u32>, u32) {
        (ladder(&env), threshold(&env))
    }

    /// The tier level `borrower` has earned (0 = none).
    pub fn get_rate_tier_level(env: Env, borrower: Address) -> u32 {
        level(&env, &borrower)
    }

    /// `borrower`'s current run of on-time installments.
    pub fn get_on_time_streak(env: Env, borrower: Address) -> u32 {
        streak(&env, &borrower)
    }
}
