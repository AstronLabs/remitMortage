// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

//! Early-exit fee on withdrawals made before a minimum commitment period
//! (#1155).
//!
//! Each deposit made while a commitment period is configured is tracked as
//! its own lot with its own maturity ledger. On withdrawal the matured part
//! of the position is drawn first, so only the slice of the withdrawn amount
//! that has to come out of still-immature lots is fee-bearing — never the
//! investor's full position. The fee is retained in pool liquidity rather
//! than sent to the treasury, so it benefits the investors who stay.

use crate::errors::PoolError;
use crate::events::emit_event;
use crate::{LendingPoolContract, LendingPoolContractArgs, LendingPoolContractClient};
use soroban_sdk::{contractimpl, contracttype, Address, Env, Symbol, Vec};

/// Hard ceiling on the early-exit fee: 10% of the early portion.
pub const MAX_EARLY_EXIT_FEE_BPS: u32 = 1_000;

#[contracttype]
#[derive(Clone)]
pub enum EarlyExitKey {
    /// Ledgers a deposit must stay in the pool before it can leave fee-free.
    /// Absent or `0` disables the fee.
    MinCommitmentLedgers,
    /// Fee charged on the early portion of a withdrawal, in basis points.
    EarlyExitFeeBps,
    /// An investor's deposits still inside the commitment period.
    CommitmentLots(Address),
    /// Running total of early-exit fees retained by the pool.
    TotalEarlyExitFees,
}

/// One deposit still inside its commitment period.
#[contracttype]
#[derive(Clone, Debug, PartialEq)]
pub struct CommitmentLot {
    pub amount: i128,
    pub matures_ledger: u32,
}

fn min_commitment_ledgers(env: &Env) -> u32 {
    env.storage()
        .instance()
        .get(&EarlyExitKey::MinCommitmentLedgers)
        .unwrap_or(0)
}

pub(crate) fn fee_bps(env: &Env) -> u32 {
    env.storage()
        .instance()
        .get(&EarlyExitKey::EarlyExitFeeBps)
        .unwrap_or(0)
}

/// The investor's lots that have not yet matured, oldest first.
fn immature_lots(env: &Env, investor: &Address) -> Vec<CommitmentLot> {
    let now = env.ledger().sequence();
    let stored: Vec<CommitmentLot> = env
        .storage()
        .persistent()
        .get(&EarlyExitKey::CommitmentLots(investor.clone()))
        .unwrap_or_else(|| Vec::new(env));
    let mut out = Vec::new(env);
    for lot in stored.iter() {
        if now < lot.matures_ledger && lot.amount > 0 {
            out.push_back(lot);
        }
    }
    out
}

fn store_lots(env: &Env, investor: &Address, lots: &Vec<CommitmentLot>) {
    let key = EarlyExitKey::CommitmentLots(investor.clone());
    if lots.is_empty() {
        env.storage().persistent().remove(&key);
    } else {
        env.storage().persistent().set(&key, lots);
    }
}

/// Records a new deposit lot. A no-op while no commitment period is set.
pub(crate) fn record_deposit(env: &Env, investor: &Address, amount: i128) {
    let period = min_commitment_ledgers(env);
    if period == 0 || amount <= 0 {
        return;
    }
    let mut lots = immature_lots(env, investor);
    lots.push_back(CommitmentLot {
        amount,
        matures_ledger: env.ledger().sequence().saturating_add(period),
    });
    store_lots(env, investor, &lots);
}

/// The part of withdrawing `amount` out of a `deposited` position that must
/// come from immature lots, once the matured part has been used up.
pub(crate) fn early_portion(env: &Env, investor: &Address, deposited: i128, amount: i128) -> i128 {
    let mut immature: i128 = crate::term_yield::immature_amount(env, investor);
    for lot in immature_lots(env, investor).iter() {
        immature = immature.saturating_add(lot.amount);
    }
    let matured = deposited.saturating_sub(immature.min(deposited)).max(0);
    amount.saturating_sub(matured).max(0)
}

/// The early-exit fee owed on an early portion, rounded up in the pool's
/// favour like the other withdrawal fees.
pub(crate) fn fee_for(env: &Env, early: i128) -> i128 {
    let bps = fee_bps(env).min(MAX_EARLY_EXIT_FEE_BPS) as i128;
    if early <= 0 || bps == 0 {
        return 0;
    }
    crate::round_up_div(early.saturating_mul(bps), 10_000)
}

/// Removes `early` from the investor's immature lots, newest first, so the
/// lots that remain are the ones closest to maturity. Term deposits (#1174)
/// sit alongside the plain lots and the latest-maturing lot goes first; their
/// bonus is banked before they shrink.
pub(crate) fn consume(env: &Env, investor: &Address, early: i128) {
    crate::term_yield::settle(env, investor);
    let mut plain = immature_lots(env, investor);
    let mut term = crate::term_yield::load_lots(env, investor);

    if term.is_empty() {
        let mut left = early;
        let mut kept: Vec<CommitmentLot> = Vec::new(env);
        let mut i = plain.len();
        while i > 0 {
            i -= 1;
            let mut lot = plain.get(i).unwrap();
            if left > 0 {
                let take = left.min(lot.amount);
                lot.amount -= take;
                left -= take;
            }
            if lot.amount > 0 {
                kept.push_front(lot);
            }
        }
        store_lots(env, investor, &kept);
        return;
    }

    let mut left = early;
    while left > 0 {
        // (is_term, index, matures_ledger) of the latest-maturing lot with funds.
        let mut best: Option<(bool, u32, u32)> = None;
        for i in 0..plain.len() {
            let lot = plain.get(i).unwrap();
            if lot.amount > 0 && best.map_or(true, |(_, _, m)| lot.matures_ledger >= m) {
                best = Some((false, i, lot.matures_ledger));
            }
        }
        for i in 0..term.len() {
            let lot = term.get(i).unwrap();
            if lot.amount > 0 && best.map_or(true, |(_, _, m)| lot.matures_ledger > m) {
                best = Some((true, i, lot.matures_ledger));
            }
        }
        let Some((is_term, i, _)) = best else { break };
        if is_term {
            let mut lot = term.get(i).unwrap();
            let take = left.min(lot.amount);
            lot.amount -= take;
            left -= take;
            term.set(i, lot);
        } else {
            let mut lot = plain.get(i).unwrap();
            let take = left.min(lot.amount);
            lot.amount -= take;
            left -= take;
            plain.set(i, lot);
        }
    }

    let mut kept_plain: Vec<CommitmentLot> = Vec::new(env);
    for lot in plain.iter() {
        if lot.amount > 0 {
            kept_plain.push_back(lot);
        }
    }
    let mut kept_term = Vec::new(env);
    for lot in term.iter() {
        if lot.amount > 0 {
            kept_term.push_back(lot);
        }
    }
    store_lots(env, investor, &kept_plain);
    crate::term_yield::store_lots(env, investor, &kept_term);
}

/// Adds a charged fee to the running total and emits an event.
pub(crate) fn record_fee(env: &Env, investor: &Address, early: i128, fee: i128) {
    if fee <= 0 {
        return;
    }
    let total: i128 = env
        .storage()
        .instance()
        .get(&EarlyExitKey::TotalEarlyExitFees)
        .unwrap_or(0);
    env.storage()
        .instance()
        .set(&EarlyExitKey::TotalEarlyExitFees, &total.saturating_add(fee));
    emit_event(
        env,
        1,
        (Symbol::new(env, "early_exit_fee"), investor.clone()),
        (early, fee),
    );
}

#[contractimpl]
impl LendingPoolContract {
    /// Configure the minimum commitment period and the fee charged on the
    /// part of a withdrawal that leaves before it. `min_commitment_ledgers
    /// == 0` disables the fee; `fee_bps` may not exceed
    /// `MAX_EARLY_EXIT_FEE_BPS`. Applies to deposits made from now on.
    /// Admin-only.
    pub fn set_early_exit_fee(
        env: Env,
        min_commitment_ledgers: u32,
        fee_bps: u32,
    ) -> Result<(), PoolError> {
        let config = Self::read_config(&env)?;
        Self::authorize_admin_action(&env, &config.admin, "set_early_exit_fee");
        if fee_bps > MAX_EARLY_EXIT_FEE_BPS {
            return Err(PoolError::FeeTooHigh);
        }
        env.storage()
            .instance()
            .set(&EarlyExitKey::MinCommitmentLedgers, &min_commitment_ledgers);
        env.storage()
            .instance()
            .set(&EarlyExitKey::EarlyExitFeeBps, &fee_bps);
        emit_event(
            &env,
            1,
            (Symbol::new(&env, "early_exit_cfg"),),
            (min_commitment_ledgers, fee_bps),
        );
        Ok(())
    }

    /// The configured minimum commitment period, in ledgers.
    pub fn get_min_commitment_ledgers(env: Env) -> u32 {
        min_commitment_ledgers(&env)
    }

    /// The configured early-exit fee, in basis points.
    pub fn get_early_exit_fee_bps(env: Env) -> u32 {
        fee_bps(&env)
    }

    /// The early-exit fee `investor` would pay to withdraw `amount` now.
    pub fn quote_early_exit_fee(env: Env, investor: Address, amount: i128) -> i128 {
        let record = Self::read_investor(&env, &investor);
        let early = early_portion(&env, &investor, record.deposited, amount);
        fee_for(&env, early)
    }

    /// Total early-exit fees retained by the pool so far.
    pub fn get_total_early_exit_fees(env: Env) -> i128 {
        env.storage()
            .instance()
            .get(&EarlyExitKey::TotalEarlyExitFees)
            .unwrap_or(0)
    }
}
