// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

//! Higher yield for longer committed investment terms (#1174).
//!
//! An admin configures yield tiers, each a commitment length and an annualised
//! bonus rate on top of the base yield. An investor picks a tier's term when
//! depositing with `deposit_with_term`; that deposit becomes a term lot which
//!
//! * earns the tier's bonus for its full committed length, at the rate in
//!   force when it was made — reconfiguring the tiers later never touches it,
//! * is also an early-exit lot (#1155), so withdrawing it before the term ends
//!   pays the early-exit fee, and
//! * stops earning the bonus once the term ends.
//!
//! A deposit made without a term (`deposit`) earns only the base yield. The
//! bonus is paid from the lockup bonus reserve, never from investor principal,
//! and an unpaid remainder stays owed for a later claim.

use crate::early_exit_fee;
use crate::errors::{PoolError, TermYieldError};
use crate::events::emit_event;
use crate::types::Tranche;
use crate::{
    LendingPoolContract, LendingPoolContractArgs, LendingPoolContractClient, BPS_SCALE,
    INSTANCE_BUMP_AMOUNT, INSTANCE_LIFETIME_THRESHOLD, LEDGERS_PER_YEAR,
};
use soroban_sdk::{contractimpl, contracttype, panic_with_error, Address, Env, Symbol, Vec};

/// Most tiers an admin can configure.
pub const MAX_TERM_TIERS: u32 = 8;
/// Ceiling on a tier's bonus: 20% a year on top of the base yield.
pub const MAX_TERM_RATE_BPS: u32 = 2_000;

/// One commitment length and the bonus it earns.
#[contracttype]
#[derive(Clone, Debug, PartialEq)]
pub struct YieldTier {
    /// Ledgers the deposit is committed for.
    pub term_ledgers: u32,
    /// Annualised bonus rate on the deposit, in basis points.
    pub rate_bps: u32,
}

#[contracttype]
#[derive(Clone)]
pub enum TermYieldKey {
    /// The configured tiers, ascending by term.
    Tiers,
    /// An investor's term deposits.
    TermLots(Address),
    /// Bonus an investor has earned and not yet been paid.
    BonusOwed(Address),
}

/// A deposit made for a chosen term. `rate_bps` is a snapshot of the tier when
/// the deposit was made.
#[contracttype]
#[derive(Clone, Debug, PartialEq)]
pub struct TermLot {
    pub amount: i128,
    pub matures_ledger: u32,
    pub rate_bps: u32,
    /// Ledger the bonus has been accrued up to.
    pub settled_through: u32,
}

fn tiers(env: &Env) -> Vec<YieldTier> {
    env.storage()
        .instance()
        .get(&TermYieldKey::Tiers)
        .unwrap_or_else(|| Vec::new(env))
}

pub(crate) fn tier_for_term(env: &Env, term_ledgers: u32) -> Option<YieldTier> {
    tiers(env).iter().find(|t| t.term_ledgers == term_ledgers)
}

pub(crate) fn load_lots(env: &Env, investor: &Address) -> Vec<TermLot> {
    env.storage()
        .persistent()
        .get(&TermYieldKey::TermLots(investor.clone()))
        .unwrap_or_else(|| Vec::new(env))
}

pub(crate) fn store_lots(env: &Env, investor: &Address, lots: &Vec<TermLot>) {
    let key = TermYieldKey::TermLots(investor.clone());
    if lots.is_empty() {
        env.storage().persistent().remove(&key);
    } else {
        env.storage().persistent().set(&key, lots);
    }
}

fn owed(env: &Env, investor: &Address) -> i128 {
    env.storage()
        .persistent()
        .get(&TermYieldKey::BonusOwed(investor.clone()))
        .unwrap_or(0)
}

fn set_owed(env: &Env, investor: &Address, amount: i128) {
    let key = TermYieldKey::BonusOwed(investor.clone());
    if amount <= 0 {
        env.storage().persistent().remove(&key);
    } else {
        env.storage().persistent().set(&key, &amount);
    }
}

/// Bonus a lot earns between its last settlement and `upto`, which is never
/// later than the lot's maturity.
fn accrual(lot: &TermLot, upto: u32) -> i128 {
    let elapsed = upto.saturating_sub(lot.settled_through) as i128;
    if elapsed == 0 || lot.amount <= 0 || lot.rate_bps == 0 {
        return 0;
    }
    lot.amount
        .saturating_mul(lot.rate_bps as i128)
        .saturating_mul(elapsed)
        / (BPS_SCALE as i128 * LEDGERS_PER_YEAR as i128)
}

/// Total of the investor's term deposits still inside their term.
pub(crate) fn immature_amount(env: &Env, investor: &Address) -> i128 {
    let now = env.ledger().sequence();
    let mut total: i128 = 0;
    for lot in load_lots(env, investor).iter() {
        if now < lot.matures_ledger {
            total = total.saturating_add(lot.amount);
        }
    }
    total
}

/// Records a deposit made for a chosen term.
pub(crate) fn record_term_deposit(env: &Env, investor: &Address, amount: i128, tier: &YieldTier) {
    if amount <= 0 {
        return;
    }
    let now = env.ledger().sequence();
    let mut lots = load_lots(env, investor);
    lots.push_back(TermLot {
        amount,
        matures_ledger: now.saturating_add(tier.term_ledgers),
        rate_bps: tier.rate_bps,
        settled_through: now,
    });
    store_lots(env, investor, &lots);
    emit_event(
        env,
        1,
        (Symbol::new(env, "term_deposit"), investor.clone()),
        (amount, tier.term_ledgers, tier.rate_bps),
    );
}

/// Banks the bonus earned so far into the investor's owed balance and drops
/// lots whose term has ended. Called before a lot is changed so the bonus a
/// withdrawn amount already earned is never lost.
pub(crate) fn settle(env: &Env, investor: &Address) {
    let lots = load_lots(env, investor);
    if lots.is_empty() {
        return;
    }
    let now = env.ledger().sequence();
    let mut total = owed(env, investor);
    let mut kept: Vec<TermLot> = Vec::new(env);
    for mut lot in lots.iter() {
        let upto = now.min(lot.matures_ledger);
        total = total.saturating_add(accrual(&lot, upto));
        lot.settled_through = lot.settled_through.max(upto);
        if now < lot.matures_ledger && lot.amount > 0 {
            kept.push_back(lot);
        }
    }
    set_owed(env, investor, total);
    store_lots(env, investor, &kept);
}

/// Bonus owed to the investor right now, without writing anything.
fn pending(env: &Env, investor: &Address) -> i128 {
    let now = env.ledger().sequence();
    let mut total = owed(env, investor);
    for lot in load_lots(env, investor).iter() {
        total = total.saturating_add(accrual(&lot, now.min(lot.matures_ledger)));
    }
    total
}

#[contractimpl]
impl LendingPoolContract {
    /// Configure the yield tiers. Replaces any earlier set; an empty list
    /// turns term deposits off. Terms must be strictly ascending and rates
    /// non-decreasing (a longer commitment never pays less), each rate at
    /// most `MAX_TERM_RATE_BPS`. Deposits already made keep the rate they were
    /// made at. Admin-only.
    pub fn set_term_yield_tiers(env: Env, new_tiers: Vec<YieldTier>) -> Result<(), TermYieldError> {
        let config = Self::read_config(&env).map_err(|_| TermYieldError::NotInitialized)?;
        Self::authorize_admin_action(&env, &config.admin, "set_term_yield_tiers");
        if new_tiers.len() > MAX_TERM_TIERS {
            return Err(TermYieldError::TooManyTiers);
        }
        let mut previous: Option<YieldTier> = None;
        for tier in new_tiers.iter() {
            if tier.term_ledgers == 0 {
                return Err(TermYieldError::InvalidTier);
            }
            if tier.rate_bps > MAX_TERM_RATE_BPS {
                return Err(TermYieldError::RateTooHigh);
            }
            if let Some(prev) = &previous {
                if tier.term_ledgers <= prev.term_ledgers || tier.rate_bps < prev.rate_bps {
                    return Err(TermYieldError::TiersNotOrdered);
                }
            }
            previous = Some(tier);
        }
        env.storage()
            .instance()
            .set(&TermYieldKey::Tiers, &new_tiers);
        env.storage()
            .instance()
            .extend_ttl(INSTANCE_LIFETIME_THRESHOLD, INSTANCE_BUMP_AMOUNT);
        emit_event(
            &env,
            1,
            (Symbol::new(&env, "term_tiers_set"),),
            (new_tiers.len(), config.admin),
        );
        Ok(())
    }

    /// The configured tiers, ascending by term.
    pub fn get_term_yield_tiers(env: Env) -> Vec<YieldTier> {
        tiers(&env)
    }

    /// The bonus rate (bps a year) a deposit of `term_ledgers` would earn
    /// today. `0` — the base rate only — for no term or an unknown one.
    pub fn get_term_rate_bps(env: Env, term_ledgers: u32) -> u32 {
        tier_for_term(&env, term_ledgers).map_or(0, |t| t.rate_bps)
    }

    /// Deposit for a committed term. `term_ledgers` must match a configured
    /// tier exactly. The deposit earns that tier's bonus, at today's rate, for
    /// the whole term, and withdrawing it earlier pays the early-exit fee, so
    /// an early-exit fee must be configured.
    pub fn deposit_with_term(
        env: Env,
        investor: Address,
        amount: i128,
        tranche: Tranche,
        term_ledgers: u32,
    ) -> Result<(), PoolError> {
        let tier = match tier_for_term(&env, term_ledgers) {
            Some(tier) => tier,
            None => panic_with_error!(&env, TermYieldError::UnknownTerm),
        };
        if early_exit_fee::fee_bps(&env) == 0 {
            panic_with_error!(&env, TermYieldError::EarlyExitFeeNotSet);
        }
        Self::deposit_impl(env, investor, amount, tranche, None, Some(tier))
    }

    /// The investor's term deposits that are still earning, or whose bonus
    /// has not been banked yet.
    pub fn get_term_lots(env: Env, investor: Address) -> Vec<TermLot> {
        load_lots(&env, &investor)
    }

    /// Term bonus the investor has earned and not yet claimed.
    pub fn get_pending_term_yield(env: Env, investor: Address) -> i128 {
        pending(&env, &investor)
    }

    /// Pays out the term bonus earned so far, capped by what the lockup bonus
    /// reserve holds; any remainder stays owed. Returns `0` when nothing is
    /// owed or the reserve is empty.
    pub fn claim_term_yield(env: Env, investor: Address) -> Result<i128, PoolError> {
        Self::check_not_paused(&env)?;
        investor.require_auth();

        settle(&env, &investor);
        let due = owed(&env, &investor);
        if due <= 0 {
            return Ok(0);
        }
        let reserve = Self::read_lockup_bonus_pool(&env);
        let payout = due.min(reserve);
        if payout <= 0 {
            return Ok(0);
        }

        set_owed(&env, &investor, due - payout);
        Self::set_lockup_bonus_pool(&env, reserve - payout);

        let config = Self::read_config(&env)?;
        let token = Self::token_client(&env, &config.token);
        token.transfer(&env.current_contract_address(), &investor, &payout);

        emit_event(
            &env,
            1,
            (Symbol::new(&env, "term_paid"), investor.clone()),
            payout,
        );
        Self::touch_investor_activity(&env, &investor);
        env.storage()
            .instance()
            .extend_ttl(INSTANCE_LIFETIME_THRESHOLD, INSTANCE_BUMP_AMOUNT);
        Ok(payout)
    }
}
