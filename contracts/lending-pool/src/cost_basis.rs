// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

//! Per-deposit cost basis lots for investor tax reporting (#1151).
//!
//! Every increase of an investor's position is recorded as its own lot with
//! the amount and the timestamp it was made, so the cost basis of a later
//! withdrawal can be worked out when deposits were made at different times.
//!
//! # Consumption order: first-in, first-out
//!
//! Every reduction of a position (a withdrawal, a cancelled first deposit, or
//! debt shares transferred away) consumes lots **oldest first**. A lot that is
//! only partly consumed keeps its remaining amount and stays the oldest open
//! lot; a fully consumed lot stays in the history with a remaining amount of
//! zero, so the history is a complete record of what was deposited.
//!
//! Lots are keyed by a per-investor sequence number, so recording a deposit
//! and consuming lots never rewrite the whole history. `open_cursor` points at
//! the oldest lot that still has a remaining amount; consumption starts there.
//!
//! Positions that already existed before lot tracking was deployed have no
//! lots for their earlier balance. Consuming more than the lots hold is
//! therefore tolerated: the lots are consumed in full and the excess is
//! ignored.

use crate::LendingPoolContract;
use crate::LendingPoolContractArgs;
use crate::LendingPoolContractClient;
use soroban_sdk::{contractimpl, contracttype, Address, Env, Vec};

#[contracttype]
#[derive(Clone)]
pub enum CostBasisKey {
    /// Number of lots ever recorded for an investor (the next lot's index).
    LotCount(Address),
    /// Index of the oldest lot that still has a remaining amount.
    OpenCursor(Address),
    /// One lot, keyed by investor and its sequence number.
    Lot(Address, u32),
}

/// One deposit lot.
#[contracttype]
#[derive(Clone, Debug, PartialEq)]
pub struct CostBasisLot {
    /// Position of the lot in the investor's history (0 is the oldest).
    pub index: u32,
    /// Amount of the deposit when it was made (token stroops).
    pub amount: i128,
    /// Part of `amount` not yet consumed by withdrawals.
    pub remaining: i128,
    /// Ledger timestamp (seconds) at which the deposit was made.
    pub deposited_at: u64,
    /// Ledger sequence at which the deposit was made.
    pub deposited_ledger: u32,
}

fn lot_count(env: &Env, investor: &Address) -> u32 {
    env.storage()
        .persistent()
        .get(&CostBasisKey::LotCount(investor.clone()))
        .unwrap_or(0)
}

fn open_cursor(env: &Env, investor: &Address) -> u32 {
    env.storage()
        .persistent()
        .get(&CostBasisKey::OpenCursor(investor.clone()))
        .unwrap_or(0)
}

/// Record a new lot for an increase of `investor`'s position.
pub(crate) fn record_lot(env: &Env, investor: &Address, amount: i128) {
    if amount <= 0 {
        return;
    }
    let index = lot_count(env, investor);
    let lot = CostBasisLot {
        index,
        amount,
        remaining: amount,
        deposited_at: env.ledger().timestamp(),
        deposited_ledger: env.ledger().sequence(),
    };
    let storage = env.storage().persistent();
    storage.set(&CostBasisKey::Lot(investor.clone(), index), &lot);
    storage.set(&CostBasisKey::LotCount(investor.clone()), &(index + 1));
}

/// Consume `amount` from `investor`'s lots, oldest first.
pub(crate) fn consume_fifo(env: &Env, investor: &Address, amount: i128) {
    if amount <= 0 {
        return;
    }
    let storage = env.storage().persistent();
    let count = lot_count(env, investor);
    let mut cursor = open_cursor(env, investor);
    let mut left = amount;

    while left > 0 && cursor < count {
        let key = CostBasisKey::Lot(investor.clone(), cursor);
        let mut lot: CostBasisLot = match storage.get(&key) {
            Some(lot) => lot,
            None => break,
        };
        let take = lot.remaining.min(left);
        lot.remaining -= take;
        left -= take;
        storage.set(&key, &lot);
        if lot.remaining == 0 {
            cursor += 1;
        }
    }

    if cursor != open_cursor(env, investor) {
        storage.set(&CostBasisKey::OpenCursor(investor.clone()), &cursor);
    }
}

#[contractimpl]
impl LendingPoolContract {
    /// An investor's complete lot history, oldest first. Read-only.
    ///
    /// Every deposit is listed with its original amount, what remains of it
    /// after first-in-first-out withdrawals, and when it was made; fully
    /// consumed lots are kept with a remaining amount of zero. Empty for an
    /// investor with no recorded deposits.
    pub fn get_cost_basis_lots(env: Env, investor: Address) -> Vec<CostBasisLot> {
        let mut lots = Vec::new(&env);
        for index in 0..lot_count(&env, &investor) {
            if let Some(lot) = env
                .storage()
                .persistent()
                .get(&CostBasisKey::Lot(investor.clone(), index))
            {
                lots.push_back(lot);
            }
        }
        lots
    }
}
