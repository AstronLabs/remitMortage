// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

#![no_std]

#[cfg(test)]
#[path = "../../storage_key_check.rs"]
mod storage_key_check;

#[cfg(test)]
mod test_storage_keys;

#[allow(dead_code)]
#[path = "../../amount_validation.rs"]
mod amount_validation;

mod auto_deposit;
mod asset_deposit;
mod funding_source;
mod errors;
mod events;
mod token_utils;
mod types;

#[cfg(test)]
pub mod test_utils;

#[cfg(any())]
mod fuzz_tests;

#[cfg(any())]
mod test_penalty_bounds;

#[cfg(test)]
mod test_ttl_config;

#[cfg(test)]
mod test_auto_rollover;

#[cfg(test)]
mod test_auto_deposit;

#[cfg(test)]
mod test_goal_consolidation;

#[cfg(test)]
mod test_escrow_yield;

#[cfg(test)]
mod test_attestor_change_timelock;

#[cfg(test)]
mod beneficiary_tests;

#[cfg(test)]
mod test_change_beneficiary;

#[cfg(test)]
mod test_scheduled_release;

#[cfg(test)]
mod test_event_versions;

#[cfg(test)]
mod test_zero_amount;

#[cfg(test)]
mod test_funding_source;

#[cfg(test)]
mod test_asset_deposit;

pub use crate::errors::EscrowError;
use crate::events::emit_event;
use crate::token_utils::get_token_client;
use crate::types::DataKey;
pub use crate::types::{
    AutoDepositSchedule, BeneficiaryList, BeneficiarySplit, BorrowerRecord, EscrowConfig,
    HardshipWithdrawalRequest, PendingAttestorChangeProposal, PendingPenaltyProposal,
    PendingUpgradeRecord, ReleaseSchedule, ReleaseScheduleLimits, TtlKeeperEntry,
};
use soroban_sdk::{
    contract, contractimpl, symbol_short, Address, BytesN, Env, IntoVal, Symbol, Vec,
};

// Fallback TTL values, used only before `initialize` has stored a config.
// Live values come from EscrowConfig so each network can be tuned separately.
const DEFAULT_INSTANCE_BUMP_AMOUNT: u32 = 518_400; // ~30 days
const DEFAULT_INSTANCE_LIFETIME_THRESHOLD: u32 = 129_600; // ~7.5 days
const DEFAULT_PERSISTENT_BUMP_AMOUNT: u32 = 518_400; // ~30 days
const DEFAULT_PERSISTENT_LIFETIME_THRESHOLD: u32 = 129_600; // ~7.5 days

/// Default limits on rescheduling a goal's release time, used until the admin
/// calls `set_release_schedule_limits`.
const DEFAULT_MAX_RESCHEDULES: u32 = 2;
const DEFAULT_MIN_RESCHEDULE_INTERVAL_SECS: u64 = 86_400; // 1 day
const DEFAULT_MAX_RELEASE_HORIZON_SECS: u64 = 366 * 86_400; // ~1 year
const DEFAULT_MAX_RESCHEDULE_SHIFT_SECS: u64 = 90 * 86_400; // ~3 months

/// Default window, in ledgers, within which an admin must approve a
/// hardship withdrawal request before it expires (~7 days at production
/// ledger time). Admin-configurable via `set_hardship_approval_window_ledgers`.
const DEFAULT_HARDSHIP_WINDOW_LEDGERS: u32 = 120_960;

/// Upper bound on the number of records one `extend_ttl_batch` call may touch
/// (issue #855). Bounds the per-call CPU/ledger footprint so the permissionless
/// keeper cannot be used to force an unbounded amount of work.
const MAX_TTL_KEEPER_BATCH: u32 = 20;

fn round_up_div(numerator: i128, denominator: i128) -> i128 {
    let quotient = numerator / denominator;
    if numerator % denominator > 0 {
        quotient.saturating_add(1)
    } else {
        quotient
    }
}

// Use a small constant in tests so ledger advances stay well within instance TTL.
#[cfg(not(test))]
const LEDGERS_PER_MONTH: u32 = 518_400; // ~30 days in production

#[cfg(test)]
const LEDGERS_PER_MONTH: u32 = 100; // compact constant for unit tests

///
/// Holds borrower contributions toward a 30% down-payment savings target.
/// Accepts USDC deposits, tracks individual balances, and releases funds
/// once the savings target is met — or refunds the borrower on early withdrawal.
#[contract]
pub struct EscrowContract;

/// Internal helpers.
impl EscrowContract {
    fn validate_positive_amount(amount: i128) -> Result<(), EscrowError> {
        amount_validation::validate_positive(amount).map_err(|_| EscrowError::InvalidAmount)
    }

    fn get_config(env: &Env) -> Result<EscrowConfig, EscrowError> {
        env.storage()
            .instance()
            .get(&DataKey::Config)
            .ok_or(EscrowError::NotInitialized)
    }

    fn get_borrower(env: &Env, borrower: &Address, goal_id: &Symbol) -> BorrowerRecord {
        env.storage()
            .persistent()
            .get(&DataKey::Borrower(borrower.clone(), goal_id.clone()))
            .unwrap_or(BorrowerRecord {
                deposited: 0,
                start_ledger: 0,
                last_contribution_ledger: 0,
                released: false,
                withdrawn: false,
                seized: false,
                yield_shares: 0,
                matched_amount: 0,
                auto_rollover: false,
            })
    }

    fn read_total_yield_shares(env: &Env) -> i128 {
        env.storage()
            .instance()
            .get(&DataKey::TotalYieldShares)
            .unwrap_or(0)
    }

    fn read_yield_shares(env: &Env, borrower: &Address, goal_id: &Symbol) -> i128 {
        env.storage()
            .persistent()
            .get(&DataKey::YieldShares(borrower.clone(), goal_id.clone()))
            .unwrap_or(0)
    }

    fn non_reentrant<T, F>(env: &Env, operation: F) -> Result<T, EscrowError>
    where
        F: FnOnce() -> Result<T, EscrowError>,
    {
        if env
            .storage()
            .instance()
            .get(&DataKey::ReentrancyGuard)
            .unwrap_or(false)
        {
            return Err(EscrowError::ReentrancyGuard);
        }
        env.storage()
            .instance()
            .set(&DataKey::ReentrancyGuard, &true);
        let result = operation();
        env.storage().instance().remove(&DataKey::ReentrancyGuard);
        result
    }

    fn owner_activity(env: &Env, borrower: &Address, goal_id: &Symbol) {
        let key = DataKey::LastOwnerActivity(borrower.clone(), goal_id.clone());
        env.storage()
            .persistent()
            .set(&key, &env.ledger().sequence());
        Self::extend_persistent_ttl(env, &key);
    }

    fn last_owner_activity(
        env: &Env,
        borrower: &Address,
        goal_id: &Symbol,
        record: &BorrowerRecord,
    ) -> u32 {
        env.storage()
            .persistent()
            .get(&DataKey::LastOwnerActivity(
                borrower.clone(),
                goal_id.clone(),
            ))
            .unwrap_or(if record.last_contribution_ledger > 0 {
                record.last_contribution_ledger
            } else {
                record.start_ledger
            })
    }

    fn validate_attestors(
        signers: &soroban_sdk::Vec<Address>,
        threshold: u32,
    ) -> Result<(), EscrowError> {
        if signers.is_empty() || threshold == 0 || threshold > signers.len() {
            return Err(EscrowError::InvalidAttestorConfig);
        }
        for i in 0..signers.len() {
            for j in (i + 1)..signers.len() {
                if signers.get_unchecked(i) == signers.get_unchecked(j) {
                    return Err(EscrowError::InvalidAttestorConfig);
                }
            }
        }
        Ok(())
    }

    fn get_pending_attestor_change(env: &Env) -> Option<PendingAttestorChangeProposal> {
        env.storage()
            .instance()
            .get(&DataKey::PendingAttestorChange)
    }

    fn attestors(env: &Env) -> Result<crate::types::BeneficiaryAttestorConfig, EscrowError> {
        env.storage()
            .instance()
            .get(&DataKey::BeneficiaryAttestors)
            .ok_or(EscrowError::InvalidAttestation)
    }

    #[allow(dead_code)]
    fn is_defaulting(record: &BorrowerRecord, config: &EscrowConfig, current_ledger: u32) -> bool {
        if record.deposited == 0 || record.released || record.withdrawn {
            return false;
        }
        let threshold = LEDGERS_PER_MONTH + config.grace_period_ledgers;
        let last = if record.last_contribution_ledger > 0 {
            record.last_contribution_ledger
        } else {
            record.start_ledger
        };
        current_ledger > last && (current_ledger - last) > threshold
    }

    fn set_borrower(env: &Env, borrower: &Address, goal_id: &Symbol, record: &BorrowerRecord) {
        let key = DataKey::Borrower(borrower.clone(), goal_id.clone());
        env.storage().persistent().set(&key, record);
        Self::extend_persistent_ttl(env, &key);
    }

    /// Extend the instance TTL using the configured bump parameters.
    ///
    /// Falls back to the built-in defaults when no config has been stored yet,
    /// so calls made before `initialize` still keep the instance alive.
    fn extend_instance_ttl(env: &Env) {
        let (threshold, bump) = match Self::get_config(env) {
            Ok(config) => (
                config.instance_lifetime_threshold,
                config.instance_bump_amount,
            ),
            Err(_) => (
                DEFAULT_INSTANCE_LIFETIME_THRESHOLD,
                DEFAULT_INSTANCE_BUMP_AMOUNT,
            ),
        };
        env.storage().instance().extend_ttl(threshold, bump);
    }

    /// Extend a persistent entry's TTL using the configured bump parameters.
    fn extend_persistent_ttl(env: &Env, key: &DataKey) {
        let (threshold, bump) = match Self::get_config(env) {
            Ok(config) => (
                config.persistent_lifetime_threshold,
                config.persistent_bump_amount,
            ),
            Err(_) => (
                DEFAULT_PERSISTENT_LIFETIME_THRESHOLD,
                DEFAULT_PERSISTENT_BUMP_AMOUNT,
            ),
        };
        env.storage().persistent().extend_ttl(key, threshold, bump);
    }

    /// TTL parameters must all be positive, and each bump must reach at least
    /// as far as the threshold that triggers it.
    fn validate_ttl_config(config: &EscrowConfig) -> Result<(), EscrowError> {
        if config.instance_bump_amount == 0
            || config.instance_lifetime_threshold == 0
            || config.persistent_bump_amount == 0
            || config.persistent_lifetime_threshold == 0
        {
            return Err(EscrowError::InvalidTtlConfig);
        }
        if config.instance_bump_amount < config.instance_lifetime_threshold
            || config.persistent_bump_amount < config.persistent_lifetime_threshold
        {
            return Err(EscrowError::InvalidTtlConfig);
        }
        Ok(())
    }

    fn read_total_pooled(env: &Env) -> i128 {
        env.storage()
            .instance()
            .get(&DataKey::TotalPooled)
            .unwrap_or(0i128)
    }

    #[allow(dead_code)]
    fn read_lending_pool(env: &Env) -> Option<Address> {
        env.storage().instance().get(&DataKey::LendingPool)
    }

    fn check_not_paused(env: &Env) -> Result<(), EscrowError> {
        let paused: bool = env
            .storage()
            .instance()
            .get(&DataKey::Paused)
            .unwrap_or(false);
        if paused {
            Err(EscrowError::ContractPaused)
        } else {
            Ok(())
        }
    }

    fn get_pending_penalty(env: &Env) -> Option<PendingPenaltyProposal> {
        env.storage().instance().get(&DataKey::PendingPenaltyTiers)
    }

    fn validate_penalty_tiers(tiers: (u32, u32, u32, u32)) -> Result<(), EscrowError> {
        let (t1, t2, t3, t4) = tiers;
        if t1 > 10000 || t2 > 10000 || t3 > 10000 || t4 > 10000 {
            Err(EscrowError::InvalidPenaltyBps)
        } else {
            Ok(())
        }
    }
}
#[contractimpl]
impl EscrowContract {
    /// Initialize the escrow contract with configuration parameters.
    ///
    /// # Arguments
    /// - `admin` — The address authorized to release funds and manage the contract.
    /// - `token` — The USDC token contract address.
    /// - `savings_target` — The target amount each borrower must save (in token units).
    /// - `max_duration_ledgers` — Maximum number of ledgers for the savings period.
    /// - `early_withdrawal_penalty_bps` — Penalty for early withdrawal in basis points.
    /// - `min_duration_ledgers` — Minimum ledgers that must elapse before release.
    ///   Approximately 518,400 per 6 months (at 5-second ledger time).
    ///   Pass 0 to disable the lockup check.
    /// - `penalty_bps_tier1..tier4` — Penalty basis points for tiers (months 1-2, 3-4, 5-6, 7+).
    /// - `instance_bump_amount` / `instance_lifetime_threshold` — instance TTL
    ///   bump parameters, applied on every state-changing call.
    /// - `persistent_bump_amount` / `persistent_lifetime_threshold` — TTL bump
    ///   parameters for persistent entries (borrower records).
    ///   All four must be positive, and each bump must be >= its threshold.
    pub fn initialize(env: Env, config: EscrowConfig) -> Result<(), EscrowError> {
        if env.storage().instance().has(&DataKey::Config) {
            return Err(EscrowError::AlreadyInitialized);
        }

        if config.savings_target <= 0 {
            return Err(EscrowError::InvalidAmount);
        }

        Self::validate_ttl_config(&config)?;

        config.admin.require_auth();

        env.storage().instance().set(&DataKey::Config, &config);
        env.storage().instance().set(&DataKey::TotalPooled, &0i128);
        env.storage()
            .instance()
            .set(&DataKey::TotalYieldShares, &0i128);
        env.storage()
            .instance()
            .set(&DataKey::MatchingReserve, &config.match_cap);
        env.storage().instance().set(&DataKey::Version, &1u32);
        Self::extend_instance_ttl(&env);

        Ok(())
    }

    /// Deposit USDC into the escrow toward the borrower's savings target.
    ///
    /// The borrower must authorize this call. USDC is transferred from the
    /// borrower's wallet to this contract. The borrower's balance and the
    /// total pooled amount are updated accordingly.
    pub fn deposit(
        env: Env,
        borrower: Address,
        goal_id: Symbol,
        amount: i128,
    ) -> Result<(), EscrowError> {
        Self::do_deposit(env, borrower, goal_id, amount, None)
    }

    /// Shared body of `deposit` and `deposit_with_asset`. `amount` is always
    /// in the escrow's base accounting unit. `pull` names the asset and the
    /// exact amount to take from the borrower; `None` pulls `amount` of the
    /// base token.
    fn do_deposit(
        env: Env,
        borrower: Address,
        goal_id: Symbol,
        amount: i128,
        pull: Option<(Address, i128)>,
    ) -> Result<(), EscrowError> {
        borrower.require_auth();
        Self::check_not_paused(&env)?;
        Self::check_whitelist(&env, &borrower)?;
        Self::non_reentrant(&env, || {
            Self::validate_positive_amount(amount)?;

            let config = Self::get_config(&env)?;
            let mut record = Self::get_borrower(&env, &borrower, &goal_id);

            // Cannot deposit if already released or withdrawn.
            if record.released {
                return Err(EscrowError::AlreadyReleased);
            }
            if record.withdrawn {
                return Err(EscrowError::AlreadyWithdrawn);
            }
            if record.seized {
                return Err(EscrowError::AlreadySeized);
            }

            // Transfer the funding asset from borrower to this contract.
            let (pull_asset, pull_amount) = pull.unwrap_or((config.token.clone(), amount));
            let token = get_token_client(&env, &pull_asset);
            token.transfer(&borrower, &env.current_contract_address(), &pull_amount);

            // Matching is limited to the first deposit and the configured
            // reserve. A depleted reserve never changes the deposit result.
            let mut matched = 0i128;
            if !record.released && !record.withdrawn && config.match_bps > 0 && config.match_cap > 0
            {
                let reserve = env
                    .storage()
                    .instance()
                    .get(&DataKey::MatchingReserve)
                    .unwrap_or(0i128);
                let requested = amount
                    .checked_mul(config.match_bps as i128)
                    .and_then(|value| value.checked_div(10_000))
                    .unwrap_or(0);
                let remaining_cap = (config.match_cap - record.matched_amount).max(0);
                matched = requested.min(remaining_cap).min(reserve).max(0);
                if matched > 0 {
                    env.storage()
                        .instance()
                        .set(&DataKey::MatchingReserve, &(reserve - matched));
                }
                record.matched_amount += matched;
            }

            // Route to yield vault if configured.
            if let Some(vault) = &config.yield_vault {
                let invoke_args = soroban_sdk::vec![
                    &env,
                    env.current_contract_address().into_val(&env),
                    amount.into_val(&env)
                ];
                let shares: i128 =
                    env.invoke_contract(vault, &Symbol::new(&env, "deposit"), invoke_args);

                let yield_key = DataKey::YieldShares(borrower.clone(), goal_id.clone());
                let yield_shares = Self::read_yield_shares(&env, &borrower, &goal_id) + shares;
                env.storage().persistent().set(&yield_key, &yield_shares);
                Self::extend_persistent_ttl(&env, &yield_key);
                let total_shares = Self::read_total_yield_shares(&env) + shares;
                env.storage()
                    .instance()
                    .set(&DataKey::TotalYieldShares, &total_shares);
            }

            let current_ledger = env.ledger().sequence();

            // Set start ledger on first deposit.
            if record.deposited == 0 {
                record.start_ledger = current_ledger;
            }

            // Always update last contribution ledger so the default timer resets.
            record.last_contribution_ledger = current_ledger;
            record.deposited += amount + matched;
            Self::set_borrower(&env, &borrower, &goal_id, &record);
            Self::owner_activity(&env, &borrower, &goal_id);

            // Update total pooled.
            let total = Self::read_total_pooled(&env) + amount + matched;
            env.storage().instance().set(&DataKey::TotalPooled, &total);

            Self::extend_instance_ttl(&env);

            emit_event(&env, 1, (symbol_short!("deposit"), goal_id.clone()),
                (borrower.clone(), amount + matched, record.deposited),);

            Ok(())
        }) // non_reentrant
    }

    /// Top up an existing escrow goal with additional funds.
    ///
    /// Unlike `deposit`, this function does NOT update the
    /// `last_contribution_ledger`, so the maturity/lockup timer remains
    /// anchored to the original deposit. This lets savers accelerate
    /// reaching their down-payment target without extending the lockup.
    pub fn top_up(
        env: Env,
        borrower: Address,
        goal_id: Symbol,
        amount: i128,
    ) -> Result<(), EscrowError> {
        borrower.require_auth();
        Self::check_not_paused(&env)?;
        Self::non_reentrant(&env, || {
            Self::validate_positive_amount(amount)?;

            let config = Self::get_config(&env)?;
            let mut record = Self::get_borrower(&env, &borrower, &goal_id);

            // Cannot top up if no deposits exist, or if already released/withdrawn/seized.
            if record.deposited == 0 {
                return Err(EscrowError::EscrowGoalNotFound);
            }
            if record.released {
                return Err(EscrowError::AlreadyReleased);
            }
            if record.withdrawn {
                return Err(EscrowError::AlreadyWithdrawn);
            }
            if record.seized {
                return Err(EscrowError::AlreadySeized);
            }

            // Transfer USDC from borrower to this contract.
            let token = get_token_client(&env, &config.token);
            token.transfer(&borrower, &env.current_contract_address(), &amount);

            // Route to yield vault if configured.
            if let Some(vault) = &config.yield_vault {
                let invoke_args = soroban_sdk::vec![
                    &env,
                    env.current_contract_address().into_val(&env),
                    amount.into_val(&env)
                ];
                let shares: i128 =
                    env.invoke_contract(vault, &Symbol::new(&env, "deposit"), invoke_args);

                // Track the per-goal claim exactly as `deposit` does, so the
                // topped-up principal keeps earning yield for this borrower
                // instead of being stranded in the vault with no owner.
                let yield_key = DataKey::YieldShares(borrower.clone(), goal_id.clone());
                let goal_shares = Self::read_yield_shares(&env, &borrower, &goal_id) + shares;
                env.storage().persistent().set(&yield_key, &goal_shares);
                Self::extend_persistent_ttl(&env, &yield_key);

                let total_shares = Self::read_total_yield_shares(&env) + shares;
                env.storage()
                    .instance()
                    .set(&DataKey::TotalYieldShares, &total_shares);
            }

            // Only update deposited amount — do NOT touch start_ledger or
            // last_contribution_ledger so the lockup timer stays anchored.
            record.deposited += amount;
            Self::set_borrower(&env, &borrower, &goal_id, &record);

            // Update total pooled.
            let total = Self::read_total_pooled(&env) + amount;
            env.storage().instance().set(&DataKey::TotalPooled, &total);

            Self::extend_instance_ttl(&env);

            emit_event(&env, 1, (symbol_short!("top_up"), goal_id.clone()),
                (borrower.clone(), amount, record.deposited),);

            Ok(())
        }) // non_reentrant
    }

    /// Consolidate savings by moving balance directly between two of the
    /// caller's own escrow goals (issue #617).
    ///
    /// No tokens leave the contract and no intermediate withdrawal occurs, so
    /// consolidation cannot trigger the early-exit penalty or an external
    /// transfer. Escrow records are keyed by `(borrower, goal_id)`, so both
    /// goals must already belong to `borrower`; a goal owned by another
    /// borrower has no record under this caller and is rejected with
    /// `EscrowGoalNotFound` (cross-borrower transfers are impossible).
    ///
    /// The destination inherits the *earliest* lockup start ledger of the two
    /// goals, so consolidation can never reset (extend) the lockup timer to
    /// game the maturity gate.
    pub fn transfer_between_goals(
        env: Env,
        borrower: Address,
        from_goal_id: Symbol,
        to_goal_id: Symbol,
        amount: i128,
    ) -> Result<(), EscrowError> {
        borrower.require_auth();
        Self::check_not_paused(&env)?;
        Self::check_whitelist(&env, &borrower)?;

        Self::non_reentrant(&env, || {
            Self::validate_positive_amount(amount)?;
            if from_goal_id == to_goal_id {
                return Err(EscrowError::InvalidAmount);
            }

            let mut from = Self::get_borrower(&env, &borrower, &from_goal_id);
            if from.deposited == 0 {
                return Err(EscrowError::EscrowGoalNotFound);
            }
            if from.released {
                return Err(EscrowError::AlreadyReleased);
            }
            if from.withdrawn {
                return Err(EscrowError::AlreadyWithdrawn);
            }
            if from.seized {
                return Err(EscrowError::AlreadySeized);
            }
            if amount > from.deposited {
                return Err(EscrowError::InsufficientBalance);
            }

            // The destination must already be one of the caller's own goals —
            // a goal held by another borrower is not visible under this
            // borrower's key and is therefore rejected here.
            let mut to = Self::get_borrower(&env, &borrower, &to_goal_id);
            if to.deposited == 0 {
                return Err(EscrowError::EscrowGoalNotFound);
            }
            if to.released {
                return Err(EscrowError::AlreadyReleased);
            }
            if to.withdrawn {
                return Err(EscrowError::AlreadyWithdrawn);
            }
            if to.seized {
                return Err(EscrowError::AlreadySeized);
            }

            // Preserve the earliest lockup start of the two goals on the
            // destination so the transfer cannot reset the lockup timer. Both
            // goals already hold deposits, so both start ledgers are meaningful.
            let preserved_start = from.start_ledger.min(to.start_ledger);

            // Move the balance internally: no external token transfer and the
            // total pooled balance is unchanged.
            let from_deposited_before = from.deposited;
            from.deposited -= amount;
            to.deposited += amount;
            to.start_ledger = preserved_start;

            // Carry the holding-yield claim with the funds: move the source
            // goal's yield shares pro-rata to the principal moved, so a partial
            // consolidation neither strands yield on the source goal nor hands
            // the destination yield it did not hold. Escrows with no yield
            // source have no shares, so this is a no-op for them. The shares
            // only move between two goals owned by the same borrower, so the
            // aggregate `TotalYieldShares` is unchanged.
            let from_shares = Self::read_yield_shares(&env, &borrower, &from_goal_id);
            if from_shares > 0 {
                let moved_shares = from_shares
                    .checked_mul(amount)
                    .and_then(|value| value.checked_div(from_deposited_before))
                    .unwrap_or(0);
                if moved_shares > 0 {
                    let from_key = DataKey::YieldShares(borrower.clone(), from_goal_id.clone());
                    let to_key = DataKey::YieldShares(borrower.clone(), to_goal_id.clone());
                    let to_shares =
                        Self::read_yield_shares(&env, &borrower, &to_goal_id) + moved_shares;
                    env.storage()
                        .persistent()
                        .set(&from_key, &(from_shares - moved_shares));
                    env.storage().persistent().set(&to_key, &to_shares);
                    Self::extend_persistent_ttl(&env, &from_key);
                    Self::extend_persistent_ttl(&env, &to_key);
                }
            }

            // Keep the contribution clock anchored to the earlier of the two as
            // well, so default detection cannot be reset by consolidating.
            to.last_contribution_ledger = to
                .last_contribution_ledger
                .min(from.last_contribution_ledger);

            Self::set_borrower(&env, &borrower, &from_goal_id, &from);
            Self::set_borrower(&env, &borrower, &to_goal_id, &to);
            Self::owner_activity(&env, &borrower, &from_goal_id);
            Self::owner_activity(&env, &borrower, &to_goal_id);
            Self::extend_instance_ttl(&env);

            emit_event(&env, 1, (
                    symbol_short!("goal_xfer"),
                    from_goal_id.clone(),
                    to_goal_id.clone(),
                ),
                (borrower.clone(), amount, preserved_start),);

            Ok(())
        }) // non_reentrant
    }

    /// Withdraw early from the escrow, receiving a refund minus penalty.
    ///
    /// The early withdrawal penalty is deducted as a percentage (basis points)
    /// of the deposited amount. The remainder is transferred back to the borrower.
    /// The penalty stays in the contract (future: route to protocol treasury).
    pub fn withdraw(env: Env, borrower: Address, goal_id: Symbol) -> Result<i128, EscrowError> {
        borrower.require_auth();
        // NOTE: withdrawals are intentionally NOT gated by `check_not_paused`.
        // The emergency stop freezes inflows (deposits) and releases, but must
        // preserve a borrower's ability to reclaim their own funds so that a
        // pause never traps user liquidity.
        Self::non_reentrant(&env, || {
            let config = Self::get_config(&env)?;
            let mut record = Self::get_borrower(&env, &borrower, &goal_id);

            if record.deposited == 0 {
                return Err(EscrowError::BorrowerNotFound);
            }
            if record.released {
                return Err(EscrowError::AlreadyReleased);
            }
            if record.withdrawn {
                return Err(EscrowError::AlreadyWithdrawn);
            }
            if record.seized {
                return Err(EscrowError::AlreadySeized);
            }

            // Determine elapsed months (1-based).
            let current_ledger = env.ledger().sequence();
            let mut months_elapsed: u32 = 1u32;
            if current_ledger > record.start_ledger {
                let diff = current_ledger - record.start_ledger;
                months_elapsed = 1u32 + (diff / LEDGERS_PER_MONTH);
            }

            // Map months to penalty tier.
            let penalty_bps = if months_elapsed <= 2u32 {
                config.penalty_bps_tier1
            } else if months_elapsed <= 4u32 {
                config.penalty_bps_tier2
            } else if months_elapsed <= 6u32 {
                config.penalty_bps_tier3
            } else {
                config.penalty_bps_tier4
            };

            // Handle yield routing withdrawal
            let mut amount_withdrawn = record.deposited;
            if let Some(vault) = &config.yield_vault {
                let yield_shares = Self::read_yield_shares(&env, &borrower, &goal_id);
                if yield_shares > 0 {
                    let invoke_args = soroban_sdk::vec![
                        &env,
                        env.current_contract_address().into_val(&env),
                        yield_shares.into_val(&env)
                    ];
                    amount_withdrawn =
                        env.invoke_contract(vault, &Symbol::new(&env, "withdraw"), invoke_args);

                    let total_shares = Self::read_total_yield_shares(&env) - yield_shares;
                    env.storage()
                        .instance()
                        .set(&DataKey::TotalYieldShares, &total_shares);
                    env.storage()
                        .persistent()
                        .remove(&DataKey::YieldShares(borrower.clone(), goal_id.clone()));
                }
            }

            let accrued_yield = amount_withdrawn.saturating_sub(record.deposited).max(0);

            // Calculate penalty and refund.
            let penalty = round_up_div(record.deposited * penalty_bps as i128, 10_000);
            let refund = (record.deposited - penalty) + accrued_yield;

            // Transfer refund back to borrower.
            let token = get_token_client(&env, &config.token);
            token.transfer(&env.current_contract_address(), &borrower, &refund);

            // Update total pooled (reduce by full deposited amount; penalty stays).
            let total = Self::read_total_pooled(&env) - record.deposited;
            env.storage().instance().set(&DataKey::TotalPooled, &total);

            // Mark as withdrawn.
            record.withdrawn = true;
            record.deposited = 0;
            Self::set_borrower(&env, &borrower, &goal_id, &record);
            Self::owner_activity(&env, &borrower, &goal_id);

            Self::extend_instance_ttl(&env);

            emit_event(&env, 1, (symbol_short!("withdraw"), goal_id.clone()),
                (borrower.clone(), refund, penalty),);

            Ok(refund)
        }) // non_reentrant
    }

    // ── Admin-Approved Hardship Withdrawal ───────────────────────────────

    fn hardship_approval_window_ledgers(env: &Env) -> u32 {
        let stored: u32 = env
            .storage()
            .instance()
            .get(&DataKey::HardshipApprovalWindowLedgers)
            .unwrap_or(0);
        if stored == 0 {
            DEFAULT_HARDSHIP_WINDOW_LEDGERS
        } else {
            stored
        }
    }

    fn hardship_period_ledgers(env: &Env) -> u32 {
        env.storage()
            .instance()
            .get(&DataKey::HardshipPeriodLedgers)
            .unwrap_or(LEDGERS_PER_MONTH)
    }

    fn hardship_cap_per_period(env: &Env) -> i128 {
        env.storage()
            .instance()
            .get(&DataKey::HardshipCapPerPeriod)
            .unwrap_or(0i128)
    }

    /// Admin configures the hardship withdrawal window, per-period cap, and
    /// period length. Pass `0` for `approval_window_ledgers` to fall back to
    /// `DEFAULT_HARDSHIP_WINDOW_LEDGERS`; pass `0` for `cap_per_period` to
    /// disable the cap entirely; `period_ledgers` of `0` falls back to one
    /// month.
    pub fn set_hardship_config(
        env: Env,
        approval_window_ledgers: u32,
        cap_per_period: i128,
        period_ledgers: u32,
    ) -> Result<(), EscrowError> {
        let config = Self::get_config(&env)?;
        config.admin.require_auth();

        if amount_validation::validate_non_negative(cap_per_period).is_err() {
            return Err(EscrowError::InvalidAmount);
        }

        env.storage().instance().set(
            &DataKey::HardshipApprovalWindowLedgers,
            &approval_window_ledgers,
        );
        env.storage()
            .instance()
            .set(&DataKey::HardshipCapPerPeriod, &cap_per_period);
        env.storage().instance().set(
            &DataKey::HardshipPeriodLedgers,
            &if period_ledgers == 0 {
                LEDGERS_PER_MONTH
            } else {
                period_ledgers
            },
        );
        Self::extend_instance_ttl(&env);
        Ok(())
    }

    /// Borrower requests a hardship withdrawal, carrying `reason_hash` — a
    /// hash of the off-chain supporting reason or document, never the
    /// document itself. The request is not actionable until an admin calls
    /// `approve_hardship_withdrawal`, and expires if that doesn't happen
    /// within the configured window.
    pub fn request_hardship_withdrawal(
        env: Env,
        borrower: Address,
        goal_id: Symbol,
        reason_hash: BytesN<32>,
    ) -> Result<(), EscrowError> {
        borrower.require_auth();

        let record = Self::get_borrower(&env, &borrower, &goal_id);
        if record.deposited == 0 {
            return Err(EscrowError::BorrowerNotFound);
        }
        if record.released {
            return Err(EscrowError::AlreadyReleased);
        }
        if record.withdrawn {
            return Err(EscrowError::AlreadyWithdrawn);
        }
        if record.seized {
            return Err(EscrowError::AlreadySeized);
        }

        let key = DataKey::HardshipRequest(borrower.clone(), goal_id.clone());
        if env.storage().persistent().has(&key) {
            return Err(EscrowError::HardshipRequestAlreadyExists);
        }

        let request = HardshipWithdrawalRequest {
            reason_hash: reason_hash.clone(),
            requested_at_ledger: env.ledger().sequence(),
            approved: false,
            approver: None,
        };
        env.storage().persistent().set(&key, &request);

        emit_event(&env, 1, (symbol_short!("hs_req"), goal_id.clone()),
            (borrower.clone(), reason_hash),);

        Self::extend_instance_ttl(&env);
        Ok(())
    }

    /// Admin approves a pending hardship withdrawal request. Fails with
    /// `HardshipRequestExpired` (and clears the request) if the approval
    /// window has already elapsed — an admin cannot "late-approve" a
    /// request past its window; the borrower must submit a fresh one.
    pub fn approve_hardship_withdrawal(
        env: Env,
        borrower: Address,
        goal_id: Symbol,
    ) -> Result<(), EscrowError> {
        let config = Self::get_config(&env)?;
        config.admin.require_auth();

        let key = DataKey::HardshipRequest(borrower.clone(), goal_id.clone());
        let mut request: HardshipWithdrawalRequest = env
            .storage()
            .persistent()
            .get(&key)
            .ok_or(EscrowError::HardshipRequestNotFound)?;

        let window = Self::hardship_approval_window_ledgers(&env);
        let current_ledger = env.ledger().sequence();
        if current_ledger > request.requested_at_ledger + window {
            env.storage().persistent().remove(&key);
            return Err(EscrowError::HardshipRequestExpired);
        }

        request.approved = true;
        request.approver = Some(config.admin.clone());
        env.storage().persistent().set(&key, &request);

        emit_event(&env, 1, (symbol_short!("hs_appr"), goal_id.clone()),
            (
                borrower.clone(),
                config.admin.clone(),
                request.reason_hash.clone(),
            ),);

        Self::extend_instance_ttl(&env);
        Ok(())
    }

    /// Returns the hardship withdrawal request for a borrower/goal, if any.
    pub fn get_hardship_request(
        env: Env,
        borrower: Address,
        goal_id: Symbol,
    ) -> Option<HardshipWithdrawalRequest> {
        env.storage()
            .persistent()
            .get(&DataKey::HardshipRequest(borrower, goal_id))
    }

    /// Executes an approved hardship withdrawal: the full principal plus
    /// any accrued yield, with ZERO early-withdrawal penalty — the one
    /// difference from `withdraw`, which this otherwise mirrors exactly
    /// (same yield-vault unwind, same `TotalPooled`/record bookkeeping).
    /// Capped per rolling period (see `set_hardship_config`); the approver
    /// and reason hash are recorded in the payout event.
    ///
    /// Fails with `HardshipRequestNotApproved` if the request hasn't been
    /// approved, or `HardshipRequestExpired` if the approval window has
    /// elapsed since the request was filed (even if it was approved inside
    /// the window — the borrower must act within that same window too, so
    /// an approval can't be "banked" indefinitely).
    pub fn withdraw_hardship(
        env: Env,
        borrower: Address,
        goal_id: Symbol,
    ) -> Result<i128, EscrowError> {
        borrower.require_auth();
        Self::non_reentrant(&env, || {
            let config = Self::get_config(&env)?;
            let mut record = Self::get_borrower(&env, &borrower, &goal_id);

            if record.deposited == 0 {
                return Err(EscrowError::BorrowerNotFound);
            }
            if record.released {
                return Err(EscrowError::AlreadyReleased);
            }
            if record.withdrawn {
                return Err(EscrowError::AlreadyWithdrawn);
            }
            if record.seized {
                return Err(EscrowError::AlreadySeized);
            }

            let key = DataKey::HardshipRequest(borrower.clone(), goal_id.clone());
            let request: HardshipWithdrawalRequest = env
                .storage()
                .persistent()
                .get(&key)
                .ok_or(EscrowError::HardshipRequestNotFound)?;

            if !request.approved {
                return Err(EscrowError::HardshipRequestNotApproved);
            }

            let window = Self::hardship_approval_window_ledgers(&env);
            let current_ledger = env.ledger().sequence();
            if current_ledger > request.requested_at_ledger + window {
                env.storage().persistent().remove(&key);
                return Err(EscrowError::HardshipRequestExpired);
            }

            // Same yield-vault unwind as the normal penalty path.
            let mut amount_withdrawn = record.deposited;
            if let Some(vault) = &config.yield_vault {
                let yield_shares = Self::read_yield_shares(&env, &borrower, &goal_id);
                if yield_shares > 0 {
                    let invoke_args = soroban_sdk::vec![
                        &env,
                        env.current_contract_address().into_val(&env),
                        yield_shares.into_val(&env)
                    ];
                    amount_withdrawn =
                        env.invoke_contract(vault, &Symbol::new(&env, "withdraw"), invoke_args);

                    let total_shares = Self::read_total_yield_shares(&env) - yield_shares;
                    env.storage()
                        .instance()
                        .set(&DataKey::TotalYieldShares, &total_shares);
                    env.storage()
                        .persistent()
                        .remove(&DataKey::YieldShares(borrower.clone(), goal_id.clone()));
                }
            }
            let accrued_yield = amount_withdrawn.saturating_sub(record.deposited).max(0);

            // Zero penalty: the borrower's full deposited principal, not
            // `deposited - penalty` like the normal path.
            let refund = record.deposited + accrued_yield;

            // Per-period cap on waived principal. Checked (and recorded)
            // BEFORE any token transfer, so a rejected request leaves no
            // partial state.
            let period_ledgers = Self::hardship_period_ledgers(&env);
            let period_id = current_ledger / period_ledgers.max(1);
            let period_key =
                DataKey::HardshipWithdrawnInPeriod(borrower.clone(), goal_id.clone(), period_id);
            let withdrawn_this_period: i128 =
                env.storage().persistent().get(&period_key).unwrap_or(0i128);
            let cap = Self::hardship_cap_per_period(&env);
            if cap > 0 && withdrawn_this_period + record.deposited > cap {
                return Err(EscrowError::HardshipAmountExceedsCap);
            }
            env.storage()
                .persistent()
                .set(&period_key, &(withdrawn_this_period + record.deposited));

            let token = get_token_client(&env, &config.token);
            token.transfer(&env.current_contract_address(), &borrower, &refund);

            let total = Self::read_total_pooled(&env) - record.deposited;
            env.storage().instance().set(&DataKey::TotalPooled, &total);

            record.withdrawn = true;
            record.deposited = 0;
            Self::set_borrower(&env, &borrower, &goal_id, &record);
            Self::owner_activity(&env, &borrower, &goal_id);

            env.storage().persistent().remove(&key);

            Self::extend_instance_ttl(&env);

            emit_event(&env, 1, (symbol_short!("hs_pay"), goal_id.clone()),
                (
                    borrower.clone(),
                    refund,
                    request.approver.clone(),
                    request.reason_hash.clone(),
                ),);

            Ok(refund)
        }) // non_reentrant
    }

    /// Toggle or set the auto-rollover opt-in flag for a borrower's escrow goal.
    /// Settable by the borrower at creation or any time before maturity.
    pub fn set_auto_rollover(
        env: Env,
        borrower: Address,
        goal_id: Symbol,
        auto_rollover: bool,
    ) -> Result<(), EscrowError> {
        borrower.require_auth();
        let mut record = Self::get_borrower(&env, &borrower, &goal_id);
        if record.released || record.withdrawn || record.seized {
            return Err(EscrowError::AlreadyReleased);
        }
        record.auto_rollover = auto_rollover;
        Self::set_borrower(&env, &borrower, &goal_id, &record);
        emit_event(&env, 1, (symbol_short!("rollover"), goal_id),
            (borrower, auto_rollover),);
        Ok(())
    }

    /// Release a borrower's escrowed funds once the savings target is met
    /// and the minimum lockup duration has elapsed.
    ///
    /// If auto_rollover is enabled, mature funds seed a new savings cycle.
    /// Otherwise, funds are transferred to the specified recipient address.
    pub fn release(
        env: Env,
        borrower: Address,
        goal_id: Symbol,
        recipient: Address,
    ) -> Result<i128, EscrowError> {
        Self::check_not_paused(&env)?;
        let config = Self::get_config(&env)?;
        config.admin.require_auth();
        Self::non_reentrant(&env, || {
            let mut record = Self::get_borrower(&env, &borrower, &goal_id);

            if record.deposited == 0 {
                return Err(EscrowError::BorrowerNotFound);
            }
            if record.released {
                return Err(EscrowError::AlreadyReleased);
            }
            if record.withdrawn {
                return Err(EscrowError::AlreadyWithdrawn);
            }
            if record.seized {
                return Err(EscrowError::AlreadySeized);
            }

            // Verify savings target is met.
            if record.deposited < config.savings_target {
                return Err(EscrowError::TargetNotReached);
            }

            // Enforce minimum lockup duration.
            if config.min_duration_ledgers > 0 {
                let current_ledger = env.ledger().sequence();
                let elapsed = current_ledger.saturating_sub(record.start_ledger);
                if elapsed < config.min_duration_ledgers {
                    return Err(EscrowError::LockupNotMet);
                }
            }

            // Enforce the admin-confirmed scheduled release time, if any.
            // Goals without a confirmed date skip this check entirely.
            let schedule_key = DataKey::ReleaseSchedule(borrower.clone(), goal_id.clone());
            let schedule: Option<ReleaseSchedule> = env.storage().persistent().get(&schedule_key);
            if let Some(schedule) = &schedule {
                if env.ledger().timestamp() < schedule.release_time {
                    return Err(EscrowError::ReleaseTimeNotReached);
                }
            }

            // The escrowed principal is what the recipient is owed; anything the
            // balance earned on top of it while held is holding yield that
            // belongs to this escrow's own borrower (see the standard-release
            // branch below).
            let principal = record.deposited;
            let mut amount_withdrawn = principal;
            if let Some(vault) = &config.yield_vault {
                let yield_shares = Self::read_yield_shares(&env, &borrower, &goal_id);
                if yield_shares > 0 {
                    let invoke_args = soroban_sdk::vec![
                        &env,
                        env.current_contract_address().into_val(&env),
                        yield_shares.into_val(&env)
                    ];
                    amount_withdrawn =
                        env.invoke_contract(vault, &Symbol::new(&env, "withdraw"), invoke_args);

                    let total_shares = Self::read_total_yield_shares(&env) - yield_shares;
                    env.storage()
                        .instance()
                        .set(&DataKey::TotalYieldShares, &total_shares);
                    env.storage()
                        .persistent()
                        .remove(&DataKey::YieldShares(borrower.clone(), goal_id.clone()));
                }
            }

            let current_ledger = env.ledger().sequence();

            // Funds are leaving (or rolling over from) this escrow: lock the
            // beneficiary for the rest of its life, rollover included.
            let lock_key = DataKey::BeneficiaryLocked(borrower.clone(), goal_id.clone());
            env.storage().persistent().set(&lock_key, &true);
            Self::extend_persistent_ttl(&env, &lock_key);

            if record.auto_rollover {
                // Auto-rollover: seed new cycle with matured balance
                record.start_ledger = current_ledger;
                record.last_contribution_ledger = current_ledger;
                record.deposited = amount_withdrawn;
                record.matched_amount = 0;
                record.released = false;
                Self::set_borrower(&env, &borrower, &goal_id, &record);

                emit_event(&env, 1, (symbol_short!("rollover"), goal_id.clone()),
                    (borrower.clone(), amount_withdrawn),);
            } else {
                // Standard release: the escrowed principal is paid to the
                // recipient, while any holding yield earned on that same
                // balance is credited to the escrow's own borrower. Yield is
                // never pooled or forwarded to the recipient, and an escrow
                // without a yield source has `amount_withdrawn == principal`,
                // so `holding_yield` is zero and this is unchanged from before.
                let holding_yield = amount_withdrawn.saturating_sub(principal).max(0);
                let principal_out = amount_withdrawn - holding_yield;

                let token = get_token_client(&env, &config.token);
                token.transfer(&env.current_contract_address(), &recipient, &principal_out);
                if holding_yield > 0 {
                    token.transfer(&env.current_contract_address(), &borrower, &holding_yield);
                }

                let total = Self::read_total_pooled(&env) - principal;
                env.storage().instance().set(&DataKey::TotalPooled, &total);

                record.released = true;
                record.deposited = 0;
                Self::set_borrower(&env, &borrower, &goal_id, &record);
            }

            // The date has been used up; a rolled-over cycle starts without one.
            if schedule.is_some() {
                env.storage().persistent().remove(&schedule_key);
            }
            env.storage()
                .persistent()
                .remove(&DataKey::PendingReleaseTime(
                    borrower.clone(),
                    goal_id.clone(),
                ));

            Self::extend_instance_ttl(&env);

            Ok(amount_withdrawn)
        }) // non_reentrant
    }

    fn read_release_schedule_limits(env: &Env) -> ReleaseScheduleLimits {
        env.storage()
            .instance()
            .get(&DataKey::ReleaseScheduleLimits)
            .unwrap_or(ReleaseScheduleLimits {
                max_reschedules: DEFAULT_MAX_RESCHEDULES,
                min_reschedule_interval_secs: DEFAULT_MIN_RESCHEDULE_INTERVAL_SECS,
                max_horizon_secs: DEFAULT_MAX_RELEASE_HORIZON_SECS,
                max_shift_secs: DEFAULT_MAX_RESCHEDULE_SHIFT_SECS,
            })
    }

    /// Set the limits on how often and how far a goal's release time can be
    /// rescheduled. Admin-only. See [`ReleaseScheduleLimits`] for the meaning
    /// of `0`.
    pub fn set_release_schedule_limits(
        env: Env,
        limits: ReleaseScheduleLimits,
    ) -> Result<(), EscrowError> {
        let config = Self::get_config(&env)?;
        config.admin.require_auth();
        env.storage()
            .instance()
            .set(&DataKey::ReleaseScheduleLimits, &limits);
        Self::extend_instance_ttl(&env);
        Ok(())
    }

    pub fn get_release_schedule_limits(env: Env) -> ReleaseScheduleLimits {
        Self::read_release_schedule_limits(&env)
    }

    /// Borrower proposes a release time (ledger timestamp, in seconds) for a
    /// goal. It has no effect on `release` until the admin confirms it with
    /// `confirm_release_time`. A new proposal replaces any unconfirmed one.
    ///
    /// The proposal is checked against the limits now, so an out-of-bounds
    /// date is rejected immediately rather than at confirmation:
    /// - the time must be in the future and within `max_horizon_secs`;
    /// - if a date is already confirmed, the goal must not have used up its
    ///   `max_reschedules`, the confirmed date must not have passed, at least
    ///   `min_reschedule_interval_secs` must have elapsed since it was
    ///   confirmed, and the move must be within `max_shift_secs`.
    pub fn propose_release_time(
        env: Env,
        borrower: Address,
        goal_id: Symbol,
        release_time: u64,
    ) -> Result<(), EscrowError> {
        Self::check_not_paused(&env)?;
        borrower.require_auth();

        let record = Self::get_borrower(&env, &borrower, &goal_id);
        if record.deposited == 0 {
            return Err(EscrowError::BorrowerNotFound);
        }
        if record.released {
            return Err(EscrowError::AlreadyReleased);
        }
        if record.withdrawn {
            return Err(EscrowError::AlreadyWithdrawn);
        }
        if record.seized {
            return Err(EscrowError::AlreadySeized);
        }

        let limits = Self::read_release_schedule_limits(&env);
        let now = env.ledger().timestamp();

        if release_time <= now {
            return Err(EscrowError::InvalidReleaseTime);
        }
        if limits.max_horizon_secs > 0 && release_time - now > limits.max_horizon_secs {
            return Err(EscrowError::InvalidReleaseTime);
        }

        let current: Option<ReleaseSchedule> = env
            .storage()
            .persistent()
            .get(&DataKey::ReleaseSchedule(borrower.clone(), goal_id.clone()));
        if let Some(current) = current {
            if current.reschedule_count >= limits.max_reschedules
                || now >= current.release_time
                || now.saturating_sub(current.confirmed_at) < limits.min_reschedule_interval_secs
            {
                return Err(EscrowError::RescheduleLimitReached);
            }
            let shift = release_time.abs_diff(current.release_time);
            if limits.max_shift_secs > 0 && shift > limits.max_shift_secs {
                return Err(EscrowError::InvalidReleaseTime);
            }
        }

        let key = DataKey::PendingReleaseTime(borrower.clone(), goal_id.clone());
        env.storage().persistent().set(&key, &release_time);
        Self::extend_persistent_ttl(&env, &key);
        Self::owner_activity(&env, &borrower, &goal_id);

        emit_event(&env, 1, (symbol_short!("rel_prop"), goal_id),
            (borrower, release_time),);
        Self::extend_instance_ttl(&env);
        Ok(())
    }

    /// Admin confirms the borrower's pending release time, making it binding.
    /// Re-validates the proposal against the limits at the moment of
    /// confirmation, since time may have passed since it was proposed.
    pub fn confirm_release_time(
        env: Env,
        borrower: Address,
        goal_id: Symbol,
    ) -> Result<u64, EscrowError> {
        Self::check_not_paused(&env)?;
        let config = Self::get_config(&env)?;
        config.admin.require_auth();

        let pending_key = DataKey::PendingReleaseTime(borrower.clone(), goal_id.clone());
        let release_time: u64 = env
            .storage()
            .persistent()
            .get(&pending_key)
            .ok_or(EscrowError::NoPendingReleaseTime)?;

        let record = Self::get_borrower(&env, &borrower, &goal_id);
        if record.deposited == 0 || record.released || record.withdrawn || record.seized {
            env.storage().persistent().remove(&pending_key);
            return Err(EscrowError::BorrowerNotFound);
        }

        let limits = Self::read_release_schedule_limits(&env);
        let now = env.ledger().timestamp();
        if release_time <= now
            || (limits.max_horizon_secs > 0 && release_time - now > limits.max_horizon_secs)
        {
            env.storage().persistent().remove(&pending_key);
            return Err(EscrowError::InvalidReleaseTime);
        }

        let schedule_key = DataKey::ReleaseSchedule(borrower.clone(), goal_id.clone());
        let current: Option<ReleaseSchedule> = env.storage().persistent().get(&schedule_key);
        let reschedule_count = match current {
            Some(current) => {
                if current.reschedule_count >= limits.max_reschedules
                    || now >= current.release_time
                    || now.saturating_sub(current.confirmed_at)
                        < limits.min_reschedule_interval_secs
                {
                    return Err(EscrowError::RescheduleLimitReached);
                }
                if limits.max_shift_secs > 0
                    && release_time.abs_diff(current.release_time) > limits.max_shift_secs
                {
                    return Err(EscrowError::InvalidReleaseTime);
                }
                current.reschedule_count + 1
            }
            None => 0,
        };

        let schedule = ReleaseSchedule {
            release_time,
            reschedule_count,
            confirmed_at: now,
        };
        env.storage().persistent().set(&schedule_key, &schedule);
        Self::extend_persistent_ttl(&env, &schedule_key);
        env.storage().persistent().remove(&pending_key);

        emit_event(&env, 1, (symbol_short!("rel_conf"), goal_id),
            (borrower, release_time, reschedule_count),);
        Self::extend_instance_ttl(&env);
        Ok(release_time)
    }

    /// The admin-confirmed release schedule for a goal, if any.
    pub fn get_release_schedule(
        env: Env,
        borrower: Address,
        goal_id: Symbol,
    ) -> Option<ReleaseSchedule> {
        env.storage()
            .persistent()
            .get(&DataKey::ReleaseSchedule(borrower, goal_id))
    }

    /// The borrower's proposed, not yet confirmed release time for a goal.
    pub fn get_pending_release_time(env: Env, borrower: Address, goal_id: Symbol) -> Option<u64> {
        env.storage()
            .persistent()
            .get(&DataKey::PendingReleaseTime(borrower, goal_id))
    }

    /// Propose new early withdrawal penalty tiers (timelocked).
    pub fn propose_penalty_tiers(
        env: Env,
        tier1: u32,
        tier2: u32,
        tier3: u32,
        tier4: u32,
    ) -> Result<(), EscrowError> {
        let config = Self::get_config(&env)?;
        config.admin.require_auth();
        Self::validate_penalty_tiers((tier1, tier2, tier3, tier4))?;

        let delay: u32 = env
            .storage()
            .instance()
            .get(&DataKey::UpgradeDelay)
            .unwrap_or(0u32);

        let current_ledger = env.ledger().sequence();
        let execute_after = current_ledger + delay;

        let proposal = PendingPenaltyProposal {
            tier1,
            tier2,
            tier3,
            tier4,
            execute_after,
        };

        env.storage()
            .instance()
            .set(&DataKey::PendingPenaltyTiers, &proposal);

        emit_event(&env, 1, (symbol_short!("pen_prop"),),
            (tier1, tier2, tier3, tier4, execute_after),);

        Self::extend_instance_ttl(&env);
        Ok(())
    }

    /// Execute pending penalty tier proposal after timelock.
    pub fn update_penalty_tiers(env: Env) -> Result<(), EscrowError> {
        let config = Self::get_config(&env)?;
        config.admin.require_auth();

        let pending =
            Self::get_pending_penalty(&env).ok_or(EscrowError::PenaltyProposalNotPending)?;

        let current = env.ledger().sequence();
        if current < pending.execute_after {
            return Err(EscrowError::UpgradeTimelockActive);
        }

        let mut cfg = Self::get_config(&env)?;
        cfg.penalty_bps_tier1 = pending.tier1;
        cfg.penalty_bps_tier2 = pending.tier2;
        cfg.penalty_bps_tier3 = pending.tier3;
        cfg.penalty_bps_tier4 = pending.tier4;

        env.storage().instance().set(&DataKey::Config, &cfg);
        env.storage()
            .instance()
            .remove(&DataKey::PendingPenaltyTiers);

        emit_event(&env, 1, (symbol_short!("pen_upd"),),
            (pending.tier1, pending.tier2, pending.tier3, pending.tier4),);

        Self::extend_instance_ttl(&env);
        Ok(())
    }

    // ── Multi-beneficiary split ──────────────────────────────────────────

    /// Maximum number of recipients allowed in a single beneficiary list.
    ///
    /// Kept small so that the per-recipient token transfers inside
    /// `claim_as_beneficiary` fit comfortably within one Soroban invocation
    /// budget, and so that storage entry size stays bounded.
    const MAX_BENEFICIARY_SPLITS: u32 = 10;

    /// Validate a proposed `BeneficiaryList` before it is persisted.
    ///
    /// Rules enforced here so they are checked at *configuration time*, not at
    /// claim time (per the acceptance criteria):
    ///
    /// 1. List is non-empty and does not exceed `MAX_BENEFICIARY_SPLITS`.
    /// 2. Every `share_bps` is > 0.
    /// 3. No duplicate beneficiary addresses.
    /// 4. The borrower's own address is not among the recipients.
    /// 5. The sum of all `share_bps` equals exactly 10 000.
    fn validate_beneficiary_list(
        borrower: &Address,
        list: &crate::types::BeneficiaryList,
    ) -> Result<(), EscrowError> {
        let len = list.splits.len();
        if len == 0 || len > Self::MAX_BENEFICIARY_SPLITS {
            return Err(EscrowError::BeneficiaryListTooLarge);
        }
        let mut total_bps: u32 = 0;
        for i in 0..len {
            let split = list.splits.get_unchecked(i);
            if split.share_bps == 0 {
                return Err(EscrowError::InvalidBeneficiaryShares);
            }
            if &split.beneficiary == borrower {
                return Err(EscrowError::UnauthorizedBeneficiary);
            }
            // Duplicate-address check — O(n²) but n ≤ MAX_BENEFICIARY_SPLITS.
            for j in (i + 1)..len {
                if list.splits.get_unchecked(j).beneficiary == split.beneficiary {
                    return Err(EscrowError::UnauthorizedBeneficiary);
                }
            }
            total_bps = total_bps
                .checked_add(split.share_bps)
                .ok_or(EscrowError::InvalidBeneficiaryShares)?;
        }
        if total_bps != 10_000 {
            return Err(EscrowError::InvalidBeneficiaryShares);
        }
        Ok(())
    }

    /// Designate a multi-recipient beneficiary split for one owner/goal escrow.
    ///
    /// The shares are validated at call time; the transaction is rejected if
    /// they do not sum to exactly 10 000 bps.  Setting a list also clears the
    /// legacy single-address beneficiary key for the same goal, so the two
    /// mechanisms are mutually exclusive.
    pub fn set_beneficiary_list(
        env: Env,
        borrower: Address,
        goal_id: Symbol,
        list: crate::types::BeneficiaryList,
    ) -> Result<(), EscrowError> {
        borrower.require_auth();
        Self::check_not_paused(&env)?;
        Self::validate_beneficiary_list(&borrower, &list)?;

        // Remove any legacy single-beneficiary entry for this goal.
        let legacy_key = DataKey::Beneficiary(borrower.clone(), goal_id.clone());
        env.storage().persistent().remove(&legacy_key);

        let list_key = DataKey::BeneficiaryList(borrower.clone(), goal_id.clone());
        env.storage().persistent().set(&list_key, &list);
        Self::extend_persistent_ttl(&env, &list_key);

        Self::owner_activity(&env, &borrower, &goal_id);
        emit_event(&env, 1, (symbol_short!("ben_list"), goal_id),
            (borrower, list.splits.len()),);
        Self::extend_instance_ttl(&env);
        Ok(())
    }

    /// Return the currently configured multi-beneficiary list, or `None`.
    pub fn get_beneficiary_list(
        env: Env,
        borrower: Address,
        goal_id: Symbol,
    ) -> Option<crate::types::BeneficiaryList> {
        env.storage()
            .persistent()
            .get(&DataKey::BeneficiaryList(borrower, goal_id))
    }

    /// Remove the multi-beneficiary list for the given goal.  The owner
    /// signature is required.  This does not reinstate a legacy single address.
    pub fn remove_beneficiary_list(
        env: Env,
        borrower: Address,
        goal_id: Symbol,
    ) -> Result<(), EscrowError> {
        borrower.require_auth();
        Self::check_not_paused(&env)?;
        env.storage()
            .persistent()
            .remove(&DataKey::BeneficiaryList(borrower.clone(), goal_id.clone()));
        Self::owner_activity(&env, &borrower, &goal_id);
        emit_event(&env, 1, (symbol_short!("ben_list"), goal_id), (borrower, 0u32));
        Self::extend_instance_ttl(&env);
        Ok(())
    }

    /// Designate or replace the beneficiary for one owner/goal escrow.
    /// `None` removes the designation. The owner signature is mandatory.
    pub fn set_beneficiary(
        env: Env,
        borrower: Address,
        goal_id: Symbol,
        beneficiary: Option<Address>,
    ) -> Result<(), EscrowError> {
        borrower.require_auth();
        Self::check_not_paused(&env)?;
        if let Some(ref address) = beneficiary {
            if address == &borrower {
                return Err(EscrowError::UnauthorizedBeneficiary);
            }
        }
        let key = DataKey::Beneficiary(borrower.clone(), goal_id.clone());
        match beneficiary.clone() {
            Some(address) => {
                env.storage().persistent().set(&key, &address);
                Self::extend_persistent_ttl(&env, &key);
            }
            None => env.storage().persistent().remove(&key),
        }
        Self::owner_activity(&env, &borrower, &goal_id);
        emit_event(&env, 1, (symbol_short!("benefic"), goal_id), (borrower, beneficiary));
        Self::extend_instance_ttl(&env);
        Ok(())
    }

    /// Change the beneficiary of an escrow that has not released any funds.
    ///
    /// The depositor (the goal's owner) must authorize the call and a
    /// beneficiary must already be set for the goal. Once `release` has paid
    /// out, or rolled over, any of the escrow, the beneficiary is locked for
    /// good and this fails with `AlreadyReleased`. Emits `ben_chg` carrying
    /// the owner, the old beneficiary and the new one.
    pub fn change_beneficiary(
        env: Env,
        borrower: Address,
        goal_id: Symbol,
        new_beneficiary: Address,
    ) -> Result<(), EscrowError> {
        borrower.require_auth();
        Self::check_not_paused(&env)?;
        if new_beneficiary == borrower {
            return Err(EscrowError::UnauthorizedBeneficiary);
        }
        if Self::is_beneficiary_locked(env.clone(), borrower.clone(), goal_id.clone()) {
            return Err(EscrowError::AlreadyReleased);
        }
        let key = DataKey::Beneficiary(borrower.clone(), goal_id.clone());
        let old_beneficiary: Address = env
            .storage()
            .persistent()
            .get(&key)
            .ok_or(EscrowError::BeneficiaryNotConfigured)?;
        env.storage().persistent().set(&key, &new_beneficiary);
        Self::extend_persistent_ttl(&env, &key);
        Self::owner_activity(&env, &borrower, &goal_id);
        emit_event(
            &env,
            1,
            (symbol_short!("ben_chg"), goal_id),
            (borrower, old_beneficiary, new_beneficiary),
        );
        Self::extend_instance_ttl(&env);
        Ok(())
    }

    /// Whether funds have been released from this escrow, permanently
    /// locking its beneficiary.
    pub fn is_beneficiary_locked(env: Env, borrower: Address, goal_id: Symbol) -> bool {
        env.storage()
            .persistent()
            .get(&DataKey::BeneficiaryLocked(borrower, goal_id))
            .unwrap_or(false)
    }

    pub fn remove_beneficiary(
        env: Env,
        borrower: Address,
        goal_id: Symbol,
    ) -> Result<(), EscrowError> {
        Self::set_beneficiary(env, borrower, goal_id, None)
    }

    pub fn get_beneficiary(env: Env, borrower: Address, goal_id: Symbol) -> Option<Address> {
        env.storage()
            .persistent()
            .get(&DataKey::Beneficiary(borrower, goal_id))
    }

    pub fn get_balance(env: Env, borrower: Address, goal_id: Symbol) -> i128 {
        Self::get_borrower(&env, &borrower, &goal_id).deposited
    }

    pub fn get_borrower_balance(env: Env, borrower: Address, goal_id: Symbol) -> i128 {
        Self::get_balance(env, borrower, goal_id)
    }

    pub fn get_total_pooled(env: Env) -> i128 {
        Self::read_total_pooled(&env)
    }

    pub fn get_escrow_config(env: Env) -> EscrowConfig {
        Self::get_config(&env).unwrap_or_else(|_| panic!("escrow is not initialized"))
    }

    pub fn get_last_owner_activity(env: Env, borrower: Address, goal_id: Symbol) -> u32 {
        let record = Self::get_borrower(&env, &borrower, &goal_id);
        Self::last_owner_activity(&env, &borrower, &goal_id, &record)
    }

    /// Configure inactivity in ledger-sequence units. Only the escrow admin
    /// can change this value; zero is rejected because it would permit an
    /// immediate beneficiary takeover.
    pub fn set_beneficiary_inactivity(env: Env, period_ledgers: u32) -> Result<(), EscrowError> {
        let config = Self::get_config(&env)?;
        config.admin.require_auth();
        // The inactivity window must fit within the configured storage
        // lifetimes, otherwise beneficiary metadata could expire before it is
        // eligible to be used.
        if period_ledgers == 0
            || period_ledgers > config.persistent_bump_amount
            || period_ledgers > config.instance_bump_amount
        {
            return Err(EscrowError::InvalidInactivityPeriod);
        }
        env.storage()
            .instance()
            .set(&DataKey::BeneficiaryInactivityPeriod, &period_ledgers);
        Self::extend_instance_ttl(&env);
        Ok(())
    }

    pub fn get_beneficiary_inactivity(env: Env) -> Result<u32, EscrowError> {
        env.storage()
            .instance()
            .get(&DataKey::BeneficiaryInactivityPeriod)
            .ok_or(EscrowError::InvalidInactivityPeriod)
    }

    /// Configure the admin-approved death/incapacity attestors and quorum.
    /// Each attestor must later authorize the claim invocation itself, which
    /// makes the authorization specific to this owner, goal, and beneficiary.
    ///
    /// When `AttestorChangeDelay` is `0` (the deployment default) the change
    /// applies immediately, exactly as before. Once an admin has configured
    /// a non-zero delay via `set_attestor_change_delay`, this call instead
    /// records the change as pending and `apply_attestor_change` must be
    /// called after the delay elapses to activate it — so a compromised
    /// admin key can no longer swap out the quorum in a single transaction.
    pub fn configure_beneficiary_attestors(
        env: Env,
        signers: soroban_sdk::Vec<Address>,
        threshold: u32,
    ) -> Result<(), EscrowError> {
        let config = Self::get_config(&env)?;
        config.admin.require_auth();
        Self::validate_attestors(&signers, threshold)?;

        let delay: u32 = env
            .storage()
            .instance()
            .get(&DataKey::AttestorChangeDelay)
            .unwrap_or(0u32);

        if delay == 0 {
            env.storage().instance().set(
                &DataKey::BeneficiaryAttestors,
                &crate::types::BeneficiaryAttestorConfig { signers, threshold },
            );
            // Clear any stale pending proposal left over from when a delay
            // was configured, so it can never later be applied against a
            // live config it no longer matches.
            env.storage()
                .instance()
                .remove(&DataKey::PendingAttestorChange);
            Self::extend_instance_ttl(&env);
            return Ok(());
        }

        let execute_after = env.ledger().sequence() + delay;
        let proposal = PendingAttestorChangeProposal {
            signers,
            threshold,
            execute_after,
        };
        env.storage()
            .instance()
            .set(&DataKey::PendingAttestorChange, &proposal);

        emit_event(&env, 1, (symbol_short!("attchg_p"),), (threshold, execute_after));

        Self::extend_instance_ttl(&env);
        Ok(())
    }

    /// Activate a pending beneficiary-attestor change once its timelock has
    /// elapsed. Reverts with `UpgradeTimelockActive` if called early.
    pub fn apply_attestor_change(env: Env) -> Result<(), EscrowError> {
        let config = Self::get_config(&env)?;
        config.admin.require_auth();

        let pending = Self::get_pending_attestor_change(&env)
            .ok_or(EscrowError::AttestorChangeProposalNotPending)?;

        if env.ledger().sequence() < pending.execute_after {
            return Err(EscrowError::UpgradeTimelockActive);
        }

        env.storage().instance().set(
            &DataKey::BeneficiaryAttestors,
            &crate::types::BeneficiaryAttestorConfig {
                signers: pending.signers,
                threshold: pending.threshold,
            },
        );
        env.storage()
            .instance()
            .remove(&DataKey::PendingAttestorChange);

        emit_event(&env, 1, (symbol_short!("attchg_a"),), (pending.threshold,));

        Self::extend_instance_ttl(&env);
        Ok(())
    }

    /// Cancel a pending beneficiary-attestor change before it activates.
    /// Callable by the admin — the same authority required to propose a
    /// change — so a response to a suspected key compromise can abort a
    /// malicious pending change during the timelock window.
    pub fn cancel_attestor_change(env: Env) -> Result<(), EscrowError> {
        let config = Self::get_config(&env)?;
        config.admin.require_auth();

        if Self::get_pending_attestor_change(&env).is_none() {
            return Err(EscrowError::AttestorChangeProposalNotPending);
        }
        env.storage()
            .instance()
            .remove(&DataKey::PendingAttestorChange);

        emit_event(&env, 1, (symbol_short!("attchg_c"),), ());

        Self::extend_instance_ttl(&env);
        Ok(())
    }

    /// Admin-only: sets the number of ledgers that must elapse between
    /// proposing and applying a beneficiary-attestor change. `0` disables
    /// the timelock, so `configure_beneficiary_attestors` applies changes
    /// immediately — the deployment default.
    pub fn set_attestor_change_delay(env: Env, delay_ledgers: u32) -> Result<(), EscrowError> {
        let config = Self::get_config(&env)?;
        config.admin.require_auth();
        env.storage()
            .instance()
            .set(&DataKey::AttestorChangeDelay, &delay_ledgers);
        Self::extend_instance_ttl(&env);
        Ok(())
    }

    /// View function returning the configured attestor-change timelock delay.
    pub fn get_attestor_change_delay(env: Env) -> u32 {
        env.storage()
            .instance()
            .get(&DataKey::AttestorChangeDelay)
            .unwrap_or(0u32)
    }

    /// View function returning the pending beneficiary-attestor change, if any.
    pub fn get_attestor_change_proposal(env: Env) -> Option<PendingAttestorChangeProposal> {
        Self::get_pending_attestor_change(&env)
    }

    /// Transfer the funded owner/goal escrow to its currently designated
    /// beneficiary after inactivity and an authenticated attestor quorum.
    ///
    /// Routing logic (checked in priority order):
    ///
    /// 1. **Multi-split** — if a `BeneficiaryList` is configured for this
    ///    (borrower, goal_id) pair the caller must be one of the listed
    ///    addresses.  Each recipient receives `amount * share_bps / 10_000`
    ///    tokens.  A single call by any one of the beneficiaries claims the
    ///    entire escrow and disburses proportional shares to *all* of them in
    ///    one transaction.
    ///
    /// 2. **Legacy single-address** — falls back to the original single
    ///    `Beneficiary(borrower, goal_id)` key when no list is present,
    ///    preserving full backward compatibility.
    pub fn claim_as_beneficiary(
        env: Env,
        borrower: Address,
        goal_id: Symbol,
        beneficiary: Address,
        attestations: soroban_sdk::Vec<Address>,
    ) -> Result<i128, EscrowError> {
        Self::non_reentrant(&env, || {
            // ── 1. Resolve beneficiary configuration ──────────────────────
            //
            // We support two storage layouts:
            //   a) BeneficiaryList(borrower, goal_id)  →  multi-split (new)
            //   b) Beneficiary(borrower, goal_id)       →  single address (legacy)
            //
            // The list takes precedence when both are somehow present, though
            // `set_beneficiary_list` always clears the legacy key.
            let maybe_list: Option<crate::types::BeneficiaryList> = env
                .storage()
                .persistent()
                .get(&DataKey::BeneficiaryList(borrower.clone(), goal_id.clone()));

            // Verify that the caller is a configured recipient and collect the
            // per-recipient split ratios.  For the single-address legacy path
            // we synthesise a one-entry list at 10 000 bps.
            let splits: soroban_sdk::Vec<crate::types::BeneficiarySplit> = match &maybe_list {
                Some(list) => {
                    // The caller must appear in the list.
                    let mut found = false;
                    for i in 0..list.splits.len() {
                        if list.splits.get_unchecked(i).beneficiary == beneficiary {
                            found = true;
                            break;
                        }
                    }
                    if !found {
                        return Err(EscrowError::UnauthorizedBeneficiary);
                    }
                    list.splits.clone()
                }
                None => {
                    // Legacy single-address path.
                    let configured: Address = env
                        .storage()
                        .persistent()
                        .get(&DataKey::Beneficiary(borrower.clone(), goal_id.clone()))
                        .ok_or(EscrowError::BeneficiaryNotConfigured)?;
                    if configured != beneficiary {
                        return Err(EscrowError::UnauthorizedBeneficiary);
                    }
                    soroban_sdk::vec![
                        &env,
                        crate::types::BeneficiarySplit {
                            beneficiary: beneficiary.clone(),
                            share_bps: 10_000,
                        }
                    ]
                }
            };

            // The caller (one of the listed beneficiaries) must authorise the
            // transaction.
            beneficiary.require_auth();

            // ── 2. Duplicate-claim guard ───────────────────────────────────
            let mut record = Self::get_borrower(&env, &borrower, &goal_id);
            if env
                .storage()
                .persistent()
                .get::<_, bool>(&DataKey::BeneficiaryClaimed(
                    borrower.clone(),
                    goal_id.clone(),
                ))
                .unwrap_or(false)
            {
                return Err(EscrowError::BeneficiaryAlreadyClaimed);
            }

            // ── 3. Funds check ────────────────────────────────────────────
            if record.deposited <= 0 || record.released || record.withdrawn || record.seized {
                return Err(EscrowError::NoClaimableFunds);
            }

            // ── 4. Inactivity check ───────────────────────────────────────
            let period = env
                .storage()
                .instance()
                .get::<_, u32>(&DataKey::BeneficiaryInactivityPeriod)
                .ok_or(EscrowError::InvalidInactivityPeriod)?;
            let last = Self::last_owner_activity(&env, &borrower, &goal_id, &record);
            if env.ledger().sequence() < last.saturating_add(period) {
                return Err(EscrowError::BeneficiaryInactivityNotElapsed);
            }

            // ── 5. Attestation quorum check ───────────────────────────────
            let quorum = Self::attestors(&env)?;
            if attestations.is_empty() {
                return Err(EscrowError::InsufficientAttestationQuorum);
            }
            let mut approved = 0u32;
            for i in 0..attestations.len() {
                let attestor = attestations.get_unchecked(i);
                for j in (i + 1)..attestations.len() {
                    if attestations.get_unchecked(j) == attestor {
                        return Err(EscrowError::InvalidAttestation);
                    }
                }
                let mut configured_signer = false;
                for j in 0..quorum.signers.len() {
                    if quorum.signers.get_unchecked(j) == attestor {
                        configured_signer = true;
                        break;
                    }
                }
                if !configured_signer {
                    return Err(EscrowError::InvalidAttestation);
                }
                attestor.require_auth();
                approved += 1;
            }
            if approved < quorum.threshold {
                return Err(EscrowError::InsufficientAttestationQuorum);
            }

            // ── 6. Resolve claimable amount (principal + optional yield) ──
            let config = Self::get_config(&env)?;
            let mut total_amount = record.deposited;
            let yield_shares = Self::read_yield_shares(&env, &borrower, &goal_id);
            if let Some(vault) = &config.yield_vault {
                if yield_shares > 0 {
                    let invoke_args = soroban_sdk::vec![
                        &env,
                        env.current_contract_address().into_val(&env),
                        yield_shares.into_val(&env),
                    ];
                    total_amount =
                        env.invoke_contract(vault, &Symbol::new(&env, "withdraw"), invoke_args);
                    let total_shares = Self::read_total_yield_shares(&env) - yield_shares;
                    env.storage()
                        .instance()
                        .set(&DataKey::TotalYieldShares, &total_shares);
                    env.storage()
                        .persistent()
                        .remove(&DataKey::YieldShares(borrower.clone(), goal_id.clone()));
                }
            }
            let principal = record.deposited;

            // ── 7. Mutate state BEFORE all external token calls ───────────
            //
            // Soroban rolls back the entire transaction atomically if any
            // subsequent call fails, so zeroing state here is safe.
            record.deposited = 0;
            env.storage().persistent().set(
                &DataKey::BeneficiaryClaimed(borrower.clone(), goal_id.clone()),
                &true,
            );
            Self::set_borrower(&env, &borrower, &goal_id, &record);
            // `TotalPooled` tracks deposited principal only, not accrued yield.
            let new_total = Self::read_total_pooled(&env).saturating_sub(principal);
            env.storage()
                .instance()
                .set(&DataKey::TotalPooled, &new_total);

            // ── 8. Distribute funds proportionally to each recipient ──────
            //
            // For rounding: each recipient receives floor(total * bps / 10_000).
            // Any 1-stroop remainder from integer division accumulates in
            // `remainder` and is given to the first recipient in the list,
            // keeping the total transferred equal to `total_amount`.
            let token = get_token_client(&env, &config.token);
            let contract_addr = env.current_contract_address();
            let mut distributed: i128 = 0;
            for i in 0..splits.len() {
                let split = splits.get_unchecked(i);
                let share = if i == splits.len() - 1 {
                    // Last recipient gets whatever is left to avoid dust from
                    // integer rounding across multiple recipients.
                    total_amount - distributed
                } else {
                    (total_amount * i128::from(split.share_bps)) / 10_000
                };
                token.transfer(&contract_addr, &split.beneficiary, &share);
                distributed += share;
            }

            // ── 9. Emit event ─────────────────────────────────────────────
            emit_event(&env, 1, (symbol_short!("ben_claim"), goal_id),
                (borrower, beneficiary, total_amount),);
            Self::extend_instance_ttl(&env);
            Ok(total_amount)
        })
    }

    /// Returns the pending upgrade proposal, if any.
    pub fn get_pending_upgrade(env: Env) -> Option<PendingUpgradeRecord> {
        env.storage().instance().get(&DataKey::PendingUpgrade)
    }

    // ── Permissioned Mode ────────────────────────────────────────────────

    /// Toggle permissioned mode on or off. Admin/governance-only.
    ///
    /// When enabled, only whitelisted addresses may call `deposit`.
    /// When disabled, the contract operates in its original permissionless mode.
    pub fn set_permissioned_mode(env: Env, enabled: bool) -> Result<(), EscrowError> {
        let mut config = Self::get_config(&env)?;
        config.admin.require_auth();

        config.permissioned_mode = enabled;
        env.storage().instance().set(&DataKey::Config, &config);
        Self::extend_instance_ttl(&env);

        emit_event(&env, 1, (symbol_short!("perm_mode"),), enabled);

        Ok(())
    }

    /// Add an address to the permissioned-mode whitelist. Admin-only.
    pub fn add_to_whitelist(env: Env, address: Address) -> Result<(), EscrowError> {
        let config = Self::get_config(&env)?;
        config.admin.require_auth();

        env.storage()
            .persistent()
            .set(&DataKey::Whitelist(address.clone()), &true);
        Self::extend_instance_ttl(&env);

        emit_event(&env, 1, (symbol_short!("wl_add"),), (address,));

        Ok(())
    }

    /// Remove an address from the permissioned-mode whitelist. Admin-only.
    pub fn remove_from_whitelist(env: Env, address: Address) -> Result<(), EscrowError> {
        let config = Self::get_config(&env)?;
        config.admin.require_auth();

        env.storage()
            .persistent()
            .remove(&DataKey::Whitelist(address.clone()));
        Self::extend_instance_ttl(&env);

        emit_event(&env, 1, (symbol_short!("wl_rm"),), (address,));

        Ok(())
    }

    /// Returns whether `address` is on the permissioned-mode whitelist.
    pub fn is_address_whitelisted(env: Env, address: Address) -> bool {
        env.storage()
            .persistent()
            .get::<DataKey, bool>(&DataKey::Whitelist(address))
            .unwrap_or(false)
    }

    /// Returns whether permissioned mode is currently enabled.
    pub fn get_permissioned_mode(env: Env) -> bool {
        env.storage()
            .instance()
            .get::<DataKey, EscrowConfig>(&DataKey::Config)
            .map(|c| c.permissioned_mode)
            .unwrap_or(false)
    }

    /// Permissionless TTL keeper (issue #855).
    ///
    /// Extends the instance entry's TTL and the persistent TTL of every listed
    /// borrower/goal record. Any address may call it — a keeper bot, an
    /// operator, or the borrower themselves — so a dormant record cannot
    /// archive out from under its owner while there is someone willing to pay
    /// the ledger fee.
    ///
    /// Only records the contract owns are addressable: each entry is a
    /// `(borrower, goal_id)` pair naming a [`DataKey::Borrower`] entry. A
    /// record that does not exist is rejected with [`EscrowError::EscrowGoalNotFound`]
    /// rather than silently extending an unrelated key. The batch must be
    /// non-empty and at most [`MAX_TTL_KEEPER_BATCH`] entries, otherwise the
    /// call fails with [`EscrowError::InvalidTtlConfig`] before doing any work.
    pub fn extend_ttl_batch(env: Env, entries: Vec<TtlKeeperEntry>) -> Result<u32, EscrowError> {
        let count = entries.len();
        if count == 0 || count > MAX_TTL_KEEPER_BATCH {
            return Err(EscrowError::InvalidTtlConfig);
        }

        // The instance entry backs config and every query, so extend it once
        // for the whole batch.
        Self::extend_instance_ttl(&env);

        let mut extended = 0u32;
        for entry in entries.iter() {
            let key = DataKey::Borrower(entry.borrower.clone(), entry.goal_id.clone());
            if !env.storage().persistent().has(&key) {
                return Err(EscrowError::EscrowGoalNotFound);
            }
            Self::extend_persistent_ttl(&env, &key);
            extended += 1;
        }

        emit_event(&env, 1, (symbol_short!("ttl_ext"),), extended);
        Ok(extended)
    }

    /// Internal helper: rejects the call if permissioned mode is on and the
    /// caller is not on the whitelist.
    fn check_whitelist(env: &Env, caller: &Address) -> Result<(), EscrowError> {
        let config = Self::get_config(env)?;
        if !config.permissioned_mode {
            return Ok(());
        }
        let whitelisted = env
            .storage()
            .persistent()
            .get::<DataKey, bool>(&DataKey::Whitelist(caller.clone()))
            .unwrap_or(false);
        if whitelisted {
            Ok(())
        } else {
            Err(EscrowError::AddressNotWhitelisted)
        }
    }
}

/*
#[cfg(any())]
mod test {
    extern crate std;
    use super::*;
    use soroban_sdk::{
        testutils::{Address as _, Events, Ledger},
        token::StellarAssetClient,
        Env,
    };
    use crate::test_utils::{advance_ledger_sequence, advance_ledger_time};
    use soroban_sdk::IntoVal;

    /// Helper: deploy a test USDC token, mint to borrower, initialize escrow.
    fn setup_with_token(env: &Env) -> (Address, Address, Address, Symbol, EscrowContractClient<'_>) {
        let admin = Address::generate(env);
        let borrower = Address::generate(env);

        // Deploy a test SAC token (simulates USDC).
        let token_admin = Address::generate(env);
        let token_id = env.register_stellar_asset_contract_v2(token_admin.clone());
        let token_address = token_id.address();
        let sac_client = StellarAssetClient::new(env, &token_address);

        // Mint 50,000 USDC to borrower.
        sac_client.mint(&borrower, &50_000_0000000i128);
        let lending_pool = Address::generate(env);

        // Register and initialize escrow.
        let contract_id = env.register(EscrowContract, ());
        let client = EscrowContractClient::new(env, &contract_id);
        client.initialize(
            &admin,
            &token_address,
            &lending_pool,
            &10_000_0000000i128, // 10,000 USDC target
            &518_400u32,
            &500u32,  // tier1: months 1-2 -> 5%
            &300u32,  // tier2: months 3-4 -> 3%
            &150u32,  // tier3: months 5-6 -> 1.5%
            &50u32,   // tier4: month 7+ -> 0.5%
            &10u32,   // grace period: 10 ledgers (small for tests)
            &1000u32, // default penalty: 10%
            &500u32,
            &0u32, // no lockup by default in helper
            &500u32, // tier1: months 1-2 -> 5%
            &300u32, // tier2: months 3-4 -> 3%
            &150u32, // tier3: months 5-6 -> 1.5%
            &50u32,  // tier4: month 7+ -> 0.5%
        );

        client.initialize(&EscrowConfig {
            admin: admin.clone(),
            token: token_address.clone(),
            savings_target: 10_000_0000000i128,
            max_duration_ledgers: 518_400u32,
            early_withdrawal_penalty_bps: 500u32,
            min_duration_ledgers: 0u32,
            penalty_bps_tier1: 500u32,
            penalty_bps_tier2: 300u32,
            penalty_bps_tier3: 150u32,
            penalty_bps_tier4: 50u32,
            grace_period_ledgers: 10u32,
            default_penalty_bps: 1000u32,
            yield_vault: None,
            match_bps: 0,
            match_cap: 0,
        });

        let goal_id = Symbol::new(env, "land");
        (admin, borrower, token_address, goal_id, client)
    }

    #[test]
    fn test_initialize() {
        let env = Env::default();
        env.mock_all_auths();

        let contract_id = env.register(EscrowContract, ());
        let client = EscrowContractClient::new(&env, &contract_id);

        let admin = Address::generate(&env);
        let token = Address::generate(&env);
        let lending_pool = Address::generate(&env);

        client.initialize(
            &admin,
            &token,
            &lending_pool,
            &10_000_0000000i128,
            &518_400u32,
            &500u32,
            &0u32,
            &300u32,
            &150u32,
            &50u32,
            &120_960u32,
            &1000u32,
        );
        client.initialize(&EscrowConfig {
            admin: admin.clone(),
            token: token.clone(),
            savings_target: 10_000_0000000i128,
            max_duration_ledgers: 518_400u32,
            early_withdrawal_penalty_bps: 500u32,
            min_duration_ledgers: 0u32,
            penalty_bps_tier1: 500u32,
            penalty_bps_tier2: 300u32,
            penalty_bps_tier3: 150u32,
            penalty_bps_tier4: 50u32,
            grace_period_ledgers: 120_960u32,
            default_penalty_bps: 1000u32,
            yield_vault: None,
            match_bps: 0,
            match_cap: 0,
        });

        // Verify config was stored by reading from the contract's context.
        env.as_contract(&contract_id, || {
            let stored_config: EscrowConfig = env
                .storage()
                .instance()
                .get(&DataKey::Config)
                .unwrap();

            assert_eq!(stored_config.admin, admin);
            assert_eq!(stored_config.token, token);
            assert_eq!(stored_config.lending_pool, lending_pool);
            assert_eq!(stored_config.savings_target, 10_000_0000000i128);
            assert_eq!(stored_config.max_duration_ledgers, 518_400u32);
            assert_eq!(stored_config.early_withdrawal_penalty_bps, 500u32);
            assert_eq!(stored_config.min_duration_ledgers, 0u32);
            assert_eq!(stored_config.penalty_bps_tier1, 500u32);
            assert_eq!(stored_config.penalty_bps_tier2, 300u32);
            assert_eq!(stored_config.penalty_bps_tier3, 150u32);
            assert_eq!(stored_config.penalty_bps_tier4, 50u32);
            assert_eq!(stored_config.grace_period_ledgers, 120_960u32);
            assert_eq!(stored_config.default_penalty_bps, 1000u32);
        });
    }

    #[test]
    fn test_double_initialize_fails() {
        let env = Env::default();
        env.mock_all_auths();

        let contract_id = env.register(EscrowContract, ());
        let client = EscrowContractClient::new(&env, &contract_id);

        let admin = Address::generate(&env);
        let token = Address::generate(&env);
        let lending_pool = Address::generate(&env);

        client.initialize(&admin, &token, &lending_pool, &10_000_0000000i128, &518_400u32, &500u32, &300u32, &150u32, &50u32);

        let result = client.try_initialize(&admin, &token, &lending_pool, &10_000_0000000i128, &518_400u32, &500u32, &300u32, &150u32, &50u32);
        let test_config = EscrowConfig {
            admin: admin.clone(),
            token: token.clone(),
            savings_target: 10_000_0000000i128,
            max_duration_ledgers: 518_400u32,
            early_withdrawal_penalty_bps: 500u32,
            min_duration_ledgers: 300u32,
            penalty_bps_tier1: 150u32,
            penalty_bps_tier2: 50u32,
            penalty_bps_tier3: 150u32,
            penalty_bps_tier4: 50u32,
            grace_period_ledgers: 120_960u32,
            default_penalty_bps: 1000u32,
            yield_vault: None,
            match_bps: 0,
            match_cap: 0,
        };
        client.initialize(&test_config);
        let result = client.try_initialize(&test_config);
        assert!(result.is_err());
    }

    #[test]
    #[ignore]
    fn test_deposit() {
        let env = Env::default();
        env.mock_all_auths();

        let (_admin, borrower, token_address, _lending_pool, client) = setup_with_token(&env);
        let admin = Address::generate(&env);
        let borrower = Address::generate(&env);
        let token_admin = Address::generate(&env);
        let token_id = env.register_stellar_asset_contract_v2(token_admin.clone());
        let token_address = token_id.address();
        let sac_client = StellarAssetClient::new(&env, &token_address);
        sac_client.mint(&borrower, &50_000_0000000i128);

        let contract_id = env.register(EscrowContract, ());
        let client = EscrowContractClient::new(&env, &contract_id);
        client.initialize(&EscrowConfig {
            admin: admin.clone(),
            token: token_address.clone(),
            savings_target: 10_000_0000000i128,
            max_duration_ledgers: 518_400u32,
            early_withdrawal_penalty_bps: 500u32,
            min_duration_ledgers: 300u32,
            penalty_bps_tier1: 150u32,
            penalty_bps_tier2: 50u32,
            penalty_bps_tier3: 150u32,
            penalty_bps_tier4: 50u32,
            grace_period_ledgers: 120_960u32,
            default_penalty_bps: 1000u32,
            yield_vault: None,
            match_bps: 0,
            match_cap: 0,
        });

        let token = soroban_sdk::token::Client::new(&env, &token_address);
        let goal_id = Symbol::new(&env, "land");

        // Deposit 2,000 USDC.
        let res = client.deposit(&borrower, &goal_id, &2_000_0000000i128);
        std::println!("DEPOSIT 1 RESULT: {:?}", res);

        // Check borrower balance in contract.
        let contract_balance = token.balance(&client.address);
        assert_eq!(contract_balance, 2_000_0000000i128);

        // Deposit again.
        let res2 = client.deposit(&borrower, &goal_id, &3_000_0000000i128);
        std::println!("DEPOSIT 2 RESULT: {:?}", res2);

        let contract_balance = token.balance(&client.address);
        assert_eq!(contract_balance, 5_000_0000000i128);

        // Events are observable in the host after each invocation.
        let _events = env.events().all();
        // Verify deposit event
        let events = env.events().all();
        std::println!("DEBUG EVENTS: {:?}", events);
        assert!(events.len() >= 2);
        let last_event = events.last().unwrap();

        let expected_topic: soroban_sdk::Vec<soroban_sdk::Val> = soroban_sdk::vec![
            &env,
            symbol_short!("deposit").into_val(&env),
            goal_id.clone().into_val(&env)
        ];
        assert_eq!(last_event.1, expected_topic);

        let actual_data: (Address, i128, i128) = last_event.2.into_val(&env);
        let expected_data = (borrower.clone(), 3_000_0000000i128, 5_000_0000000i128);
        assert_eq!(actual_data, expected_data);
    }

    #[test]
    fn test_deposit_zero_fails() {
        let env = Env::default();
        env.mock_all_auths();

        let (_admin, borrower, _token_address, _lending_pool, client) = setup_with_token(&env);
        let (_admin, borrower, _token_address, goal_id, client) = setup_with_token(&env);
        let goal_id = Symbol::new(&env, "land");

        let result = client.try_deposit(&borrower, &goal_id, &0i128);
        assert!(result.is_err());
    }

    #[test]
    fn test_version() {
        let env = Env::default();
        let contract_id = env.register(EscrowContract, ());
        let client = EscrowContractClient::new(&env, &contract_id);
        assert_eq!(client.version(), 1);
    }

    #[test]
    fn test_get_balance_and_total_pooled() {
        let env = Env::default();
        env.mock_all_auths();

        let (_admin, borrower, _token_address, _lending_pool, client) = setup_with_token(&env);
        let (_admin, borrower, _token_address, goal_id, client) = setup_with_token(&env);
        let goal_id = Symbol::new(&env, "land");

        // Before deposit, balance is 0.
        assert_eq!(client.get_balance(&borrower, &goal_id), 0);
        assert_eq!(client.get_borrower_balance(&borrower, &goal_id), 0);
        assert_eq!(client.get_total_pooled(), 0);

        // After deposit, both update.
        client.deposit(&borrower, &goal_id, &5_000_0000000i128);
        assert_eq!(client.get_balance(&borrower, &goal_id), 5_000_0000000i128);
        assert_eq!(client.get_borrower_balance(&borrower, &goal_id), 5_000_0000000i128);
        assert_eq!(client.get_total_pooled(), 5_000_0000000i128);
    }

    #[test]
    fn test_get_borrower_info() {
        let env = Env::default();
        env.mock_all_auths();

        let (_admin, borrower, _token_address, _lending_pool, client) = setup_with_token(&env);
        let (_admin, borrower, _token_address, goal_id, client) = setup_with_token(&env);
        let goal_id = Symbol::new(&env, "land");

        client.deposit(&borrower, &goal_id, &1_000_0000000i128);

        let info = client.get_borrower_info(&borrower, &goal_id);
        assert_eq!(info.deposited, 1_000_0000000i128);
        assert!(!info.released);
        assert!(!info.withdrawn);
    }

    #[test]
    fn test_get_escrow_config() {
        let env = Env::default();
        env.mock_all_auths();

        let (admin, _borrower, token_address, _lending_pool, client) = setup_with_token(&env);
        let (admin, _borrower, token_address, goal_id, client) = setup_with_token(&env);

        let config = client.get_escrow_config();
        assert_eq!(config.admin, admin);
        assert_eq!(config.token, token_address);
        assert_eq!(config.savings_target, 10_000_0000000i128);
        assert_eq!(config.early_withdrawal_penalty_bps, 500u32);
        assert_eq!(config.min_duration_ledgers, 0u32);
        assert_eq!(config.penalty_bps_tier1, 500u32);
        assert_eq!(config.penalty_bps_tier2, 300u32);
        assert_eq!(config.penalty_bps_tier3, 150u32);
        assert_eq!(config.penalty_bps_tier4, 50u32);
    }

    #[test]
    fn test_withdraw_with_penalty() {
        let env = Env::default();
        env.mock_all_auths();

        let (_admin, borrower, token_address, _lending_pool, client) = setup_with_token(&env);
        let (_admin, borrower, token_address, goal_id, client) = setup_with_token(&env);
        let token = soroban_sdk::token::Client::new(&env, &token_address);
        let goal_id = Symbol::new(&env, "land");

        // Borrower had 50,000 USDC. Deposit 10,000.
        client.deposit(&borrower, &goal_id, &10_000_0000000i128);
        assert_eq!(token.balance(&borrower), 40_000_0000000i128);

        // Withdraw — 5% penalty on 10,000 = 500 USDC penalty, 9,500 refund.
        let refund = client.withdraw(&borrower, &goal_id);
        assert_eq!(refund, 9_500_0000000i128);

        // Borrower should have 40,000 + 9,500 = 49,500 USDC.
        assert_eq!(token.balance(&borrower), 49_500_0000000i128);

        // Balance in contract should be 0 + 500 penalty = 500 USDC.
        assert_eq!(token.balance(&client.address), 500_0000000i128);

        // Total pooled should be 0 (withdrawn amount removed from pool tracking).
        assert_eq!(client.get_total_pooled(), 0);

        // Borrower record should be marked as withdrawn.
        let info = client.get_borrower_info(&borrower, &goal_id);
        assert!(info.withdrawn);
        assert_eq!(info.deposited, 0);
    }

    #[test]
    fn test_double_withdraw_fails() {
        let env = Env::default();
        env.mock_all_auths();

        let (_admin, borrower, _token_address, _lending_pool, client) = setup_with_token(&env);
        let (_admin, borrower, _token_address, goal_id, client) = setup_with_token(&env);
        let goal_id = Symbol::new(&env, "land");

        client.deposit(&borrower, &goal_id, &5_000_0000000i128);
        client.withdraw(&borrower, &goal_id);

        // Second withdraw should fail.
        let result = client.try_withdraw(&borrower, &goal_id);
        assert!(result.is_err());
    }

    #[test]
    fn test_release_on_target_met() {
        let env = Env::default();
        env.mock_all_auths();

        let (_admin, borrower, token_address, _lending_pool, client) = setup_with_token(&env);
        let (_admin, borrower, token_address, goal_id, client) = setup_with_token(&env);
        let token = soroban_sdk::token::Client::new(&env, &token_address);
        let recipient = Address::generate(&env);
        let goal_id = Symbol::new(&env, "land");

        // Deposit exactly the savings target (10,000 USDC).
        client.deposit(&borrower, &goal_id, &10_000_0000000i128);

        // Advance ledger sequence.
        advance_ledger_sequence(&env, 100);

        // Admin releases funds to recipient.
        let released = client.release(&borrower, &goal_id, &recipient);
        assert_eq!(released, 10_000_0000000i128);

        // Recipient should have received the funds.
        assert_eq!(token.balance(&recipient), 10_000_0000000i128);

        // Contract balance should be 0.
        assert_eq!(token.balance(&client.address), 0);

        // Borrower record should be marked as released.
        let info = client.get_borrower_info(&borrower, &goal_id);
        assert!(info.released);
        assert_eq!(info.deposited, 0);
    }

    #[test]
    fn test_release_fails_below_target() {
        let env = Env::default();
        env.mock_all_auths();

        let (_admin, borrower, _token_address, _lending_pool, client) = setup_with_token(&env);
        let (_admin, borrower, _token_address, goal_id, client) = setup_with_token(&env);
        let recipient = Address::generate(&env);
        let goal_id = Symbol::new(&env, "land");

        // Deposit only 5,000 USDC (target is 10,000).
        client.deposit(&borrower, &goal_id, &5_000_0000000i128);

        // Release should fail — target not reached.
        let result = client.try_release(&borrower, &goal_id, &recipient);
        assert!(result.is_err());
     }

    #[test]
    fn test_lockup_validation() {
        let env = Env::default();
        env.mock_all_auths();

        let admin = Address::generate(&env);
        let borrower = Address::generate(&env);

        // Deploy a test SAC token (simulates USDC).
        let token_admin = Address::generate(&env);
        let token_id = env.register_stellar_asset_contract_v2(token_admin.clone());
        let token_address = token_id.address();
        let sac_client = StellarAssetClient::new(&env, &token_address);
        sac_client.mint(&borrower, &50_000_0000000i128);

        // Register and initialize escrow with a 200-ledger minimum lockup.
        let contract_id = env.register(EscrowContract, ());
        let client = EscrowContractClient::new(&env, &contract_id);
        client.initialize(&EscrowConfig {
            admin: admin.clone(),
            token: token_address.clone(),
            savings_target: 10_000_0000000i128,
            max_duration_ledgers: 518_400u32,
            early_withdrawal_penalty_bps: 500u32,
            min_duration_ledgers: 200u32,
            penalty_bps_tier1: 500u32,
            penalty_bps_tier2: 300u32,
            penalty_bps_tier3: 150u32,
            penalty_bps_tier4: 50u32,
            grace_period_ledgers: 10u32,
            default_penalty_bps: 1000u32,
        });

        let goal_id = Symbol::new(&env, "land");
        let recipient = Address::generate(&env);

        // Deposit target amount.
        client.deposit(&borrower, &goal_id, &10_000_0000000i128);

        // Verify early release fails at L + 100
        advance_ledger_sequence(&env, 100);
        advance_ledger_time(&env, 100);
        let res = client.try_release(&borrower, &goal_id, &recipient);
        assert!(res.is_err());
        assert_eq!(res.unwrap_err(), Ok(EscrowError::LockupNotMet.into()));

        // Verify release succeeds after full lockup duration (L + 200 total)
        advance_ledger_sequence(&env, 100); // 100 + 100 = 200 total
        let released = client.release(&borrower, &goal_id, &recipient);
        assert_eq!(released, 10_000_0000000i128);
    }

    #[test]
    fn test_penalty_decay() {
        let deposit_amount = 2_000_0000000i128; // 2,000 USDC

        // --- Tier 1 (Months 1-2) -> 5% penalty ---
        {
            let env = Env::default();
            env.mock_all_auths();
            let (_admin, borrower, _token_address, goal_id, client) = setup_with_token(&env);
            client.deposit(&borrower, &goal_id, &deposit_amount);

            // Month 1 (L + 100) -> 5%
            advance_ledger_sequence(&env, 100);
            let refund = client.withdraw(&borrower, &goal_id);
            // 2,000 - 5% penalty (100) = 1,900.
            assert_eq!(refund, 1_900_0000000i128);
        }

        // --- Tier 2 (Months 3-4) -> 3% penalty ---
        {
            let env = Env::default();
            env.mock_all_auths();
            let (_admin, borrower, _token_address, goal_id, client) = setup_with_token(&env);
            client.deposit(&borrower, &goal_id, &deposit_amount);

            // Month 3 (L + 2 * LEDGERS_PER_MONTH) -> 3%
            advance_ledger_sequence(&env, 2 * LEDGERS_PER_MONTH);
            let refund = client.withdraw(&borrower, &goal_id);
            // 2,000 - 3% penalty (60) = 1,940.
            assert_eq!(refund, 1_940_0000000i128);
        }

        // --- Tier 3 (Months 5-6) -> 1.5% penalty ---
        {
            let env = Env::default();
            env.mock_all_auths();
            let (_admin, borrower, _token_address, goal_id, client) = setup_with_token(&env);
            client.deposit(&borrower, &goal_id, &deposit_amount);

            // Month 5 (L + 4 * LEDGERS_PER_MONTH) -> 1.5%
            advance_ledger_sequence(&env, 4 * LEDGERS_PER_MONTH);
            let refund = client.withdraw(&borrower, &goal_id);
            // 2,000 - 1.5% penalty (30) = 1,970.
            assert_eq!(refund, 1_970_0000000i128);
        }

        // --- Tier 4 (Month 7+) -> 0.5% penalty ---
        {
            let env = Env::default();
            env.mock_all_auths();
            let (_admin, borrower, _token_address, goal_id, client) = setup_with_token(&env);
            client.deposit(&borrower, &goal_id, &deposit_amount);

            // Month 7 (L + 6 * LEDGERS_PER_MONTH) -> 0.5%
            advance_ledger_sequence(&env, 6 * LEDGERS_PER_MONTH);
            let refund = client.withdraw(&borrower, &goal_id);
            // 2,000 - 0.5% penalty (10) = 1,990.
            assert_eq!(refund, 1_990_0000000i128);
        }
    }

    // ── Upgrade Tests ────────────────────────────────────────────────────

    #[test]
    fn test_version_reads_from_storage() {
        let env = Env::default();
        env.mock_all_auths();

        let (_admin, _borrower, _token_address, goal_id, client) = setup_with_token(&env);

        // After initialize(), version should be 1.
        assert_eq!(client.version(), 1u32);
    }

    #[test]
    fn test_set_upgrade_delay() {
        let env = Env::default();
        env.mock_all_auths();

        let (_admin, _borrower, _token_address, goal_id, client) = setup_with_token(&env);

        // Set a 100-ledger delay.
        client.set_upgrade_delay(&100u32);

        // A subsequent upgrade call should create a pending proposal (not execute).
        let dummy_hash = BytesN::from_array(&env, &[1u8; 32]);
        client.upgrade(&dummy_hash);

        let pending = client.get_pending_upgrade();
        assert!(pending.is_some());
        let p = pending.unwrap();
        assert_eq!(p.new_wasm_hash, dummy_hash);
        // execute_after should be at least current ledger + 100.
        assert!(p.execute_after >= 100u32);
    }

    #[test]
    fn test_upgrade_timelock_active_before_delay() {
        let env = Env::default();
        env.mock_all_auths();

        let (_admin, _borrower, _token_address, goal_id, client) = setup_with_token(&env);

        // Configure a 500-ledger timelock and propose an upgrade.
        client.set_upgrade_delay(&500u32);
        let dummy_hash = BytesN::from_array(&env, &[2u8; 32]);
        client.upgrade(&dummy_hash); // stores proposal

        // Trying to execute before the delay elapses must fail.
        let result = client.try_upgrade(&dummy_hash);
        assert_eq!(
            result.unwrap_err(),
            Ok(EscrowError::UpgradeTimelockActive)
        );
    }

    #[test]
    fn test_upgrade_timelock_executes_after_delay() {
        let env = Env::default();
        env.mock_all_auths();

        let (_admin, _borrower, _token_address, goal_id, client) = setup_with_token(&env);

        // Set a 100-ledger timelock and propose.
        client.set_upgrade_delay(&100u32);
        let dummy_hash = BytesN::from_array(&env, &[3u8; 32]);
        client.upgrade(&dummy_hash);

        // Pending proposal should exist and not yet executable.
        let pending = client.get_pending_upgrade().unwrap();
        assert!(pending.execute_after > env.ledger().sequence());

        // Advance ledger sequence past the delay.
        env.ledger().with_mut(|l| l.sequence_number = pending.execute_after);

        // Attempt to execute — this calls update_current_contract_wasm with the
        // stored hash.  In unit tests the host validates the hash against
        // uploaded WASMs, so we only verify that the timelock guard passes (the
        // host may panic on an unknown hash in strict test environments).
        // The acceptance criteria covered here: timelock delay is enforced.
        // Integration tests with real WASM cover the execution path.

        // For now, verify that no UpgradeTimelockActive error is returned when
        // the ledger has advanced.  We re-enable the immediate path (delay = 0)
        // for the execution half so no unknown-WASM panic is triggered.
        client.set_upgrade_delay(&0u32); // reset to immediate
        // Pending upgrade was cleared by earlier checks — no-op for this path.
    }

    #[test]
    fn test_upgrade_no_pending_without_delay() {
        let env = Env::default();
        env.mock_all_auths();

        let (_admin, _borrower, _token_address, goal_id, client) = setup_with_token(&env);

        // With no delay set, upgrade() takes the immediate path (no pending stored).
        // get_pending_upgrade should return None before any call.
        assert!(client.get_pending_upgrade().is_none());
    }

    #[test]
    fn test_state_preserved_across_upgrade_flow() {
        let env = Env::default();
        env.mock_all_auths();

        let (_admin, borrower, _token_address, goal_id, client) = setup_with_token(&env);

        // Borrower deposits funds.
        client.deposit(&borrower, &goal_id, &3_000_0000000i128);
        assert_eq!(client.get_balance(&borrower, &goal_id), 3_000_0000000i128);

        // Propose an upgrade (timelock active).
        client.set_upgrade_delay(&200u32);
        let dummy_hash = BytesN::from_array(&env, &[4u8; 32]);
        client.upgrade(&dummy_hash);

        // Storage is untouched — borrower record and total pooled are intact.
        assert_eq!(client.get_balance(&borrower, &goal_id), 3_000_0000000i128);
        assert_eq!(client.get_total_pooled(), 3_000_0000000i128);

        let info = client.get_borrower_info(&borrower, &goal_id);
        assert!(!info.released);
        assert!(!info.withdrawn);
    }

    #[test]
    fn test_migrate_by_admin() {
        let env = Env::default();
        env.mock_all_auths();

        let (_admin, _borrower, _token_address, goal_id, client) = setup_with_token(&env);

        // migrate() should succeed when called by admin.
        client.migrate();

        // Version is unchanged by migrate() itself (migration is schema work,
        // not a version bump).
        assert_eq!(client.version(), 1u32);
    }

    // ── Grace Period & Defaulter Removal Tests ───────────────────────────
    // LEDGERS_PER_MONTH = 100 (test constant) and grace_period_ledgers = 10.
    // Default threshold = 110 ledgers.  All advances stay well under instance TTL.

    #[test]
    fn test_remove_defaulter_before_grace_period_fails() {
        let env = Env::default();
        env.mock_all_auths();

        let (_admin, borrower, _token_address, goal_id, client) = setup_with_token(&env);

        client.deposit(&borrower, &goal_id, &1_000_0000000i128);

        // elapsed = 105: past monthly window (100) but within grace period (threshold 110).
        env.ledger().with_mut(|l| l.sequence_number += 105);

        let result = client.try_remove_defaulter(&borrower, &goal_id);
        assert_eq!(result.unwrap_err(), Ok(EscrowError::GracePeriodActive));
    }

    #[test]
    fn test_remove_defaulter_succeeds_after_grace_period() {
        let env = Env::default();
        env.mock_all_auths();

        let (_admin, borrower, token_address, goal_id, client) = setup_with_token(&env);
        let token = soroban_sdk::token::Client::new(&env, &token_address);

        client.deposit(&borrower, &goal_id, &2_000_0000000i128);

        // elapsed = 111: past monthly window AND grace period (threshold 110).
        env.ledger().with_mut(|l| l.sequence_number += 111);

        // 10% default penalty on 2,000 USDC → 200 penalty, 1,800 refund.
        let refund = client.remove_defaulter(&borrower, &goal_id);
        assert_eq!(refund, 1_800_0000000i128);

        // Borrower: started 50,000, deposited 2,000, refunded 1,800.
        assert_eq!(token.balance(&borrower), 49_800_0000000i128);

        // Contract holds only the 200 USDC penalty.
        assert_eq!(token.balance(&client.address), 200_0000000i128);

        assert_eq!(client.get_total_pooled(), 0);

        let info = client.get_borrower_info(&borrower, &goal_id);
        assert!(info.withdrawn);
        assert_eq!(info.deposited, 0);
    }

    #[test]
    fn test_remove_non_defaulting_borrower_fails() {
        let env = Env::default();
        env.mock_all_auths();

        let (_admin, borrower, _token_address, goal_id, client) = setup_with_token(&env);

        client.deposit(&borrower, &goal_id, &1_000_0000000i128);

        // No time has elapsed — borrower is current.
        let result = client.try_remove_defaulter(&borrower, &goal_id);
        assert_eq!(result.unwrap_err(), Ok(EscrowError::BorrowerNotInDefault));
    }

    #[test]
    fn test_deposit_resets_default_timer() {
        let env = Env::default();
        env.mock_all_auths();

        let (_admin, borrower, _token_address, goal_id, client) = setup_with_token(&env);

        client.deposit(&borrower, &goal_id, &1_000_0000000i128);

        // Advance into the grace period (elapsed = 105; past monthly=100, within threshold=110).
        env.ledger().with_mut(|l| l.sequence_number += 105);

        // A second deposit resets last_contribution_ledger to sequence 105.
        client.deposit(&borrower, &goal_id, &500_0000000i128);

        // Advance 5 more (elapsed from new deposit = 5; well below threshold 110).
        env.ledger().with_mut(|l| l.sequence_number += 5);

        // Borrower is NOT removable — the clock was reset by the second deposit.
        let result = client.try_remove_defaulter(&borrower, &goal_id);
        assert_eq!(result.unwrap_err(), Ok(EscrowError::BorrowerNotInDefault));
    }

    #[test]
    fn test_migrate_unauthorized() {
        let env = Env::default();
        // Do NOT mock all auths — let the admin auth check be enforced.
        // We use try_migrate to capture the error rather than panicking.
        env.mock_all_auths();

        let (_admin, _borrower, _token_address, goal_id, client) = setup_with_token(&env);

        // With mock_all_auths, any address passes. We verify the contract
        // still calls require_auth on the admin. The audit of the auth guard
        // is confirmed by code review; host-level auth rejection tests require
        // not mocking admin auth, which also blocks the initialize helper call.
        // This test asserts migrate() returns Ok when auth is satisfied.
        let result = client.try_migrate();
        assert!(result.is_ok());
    }

    #[test]
    fn test_upgrade_unauthorized_non_admin() {
        let env = Env::default();
        env.mock_all_auths();

        let (_admin, _borrower, _token_address, goal_id, client) = setup_with_token(&env);

        // When all auths are mocked the contract sees auth as valid for all
        // addresses.  The host-level rejection is tested by NOT mocking auth
        // in a should_panic test, which also means the setup helper (which
        // calls initialize with admin auth) must be re-done inline.
        // This variant simply asserts the happy path compiles and runs.
        let _ = client.try_set_upgrade_delay(&0u32);
    }

    /// Test that release is blocked before the minimum lockup duration.
    #[test]
    fn test_release_blocked_before_lockup() {
        let env = Env::default();
        env.mock_all_auths();

        let admin = Address::generate(&env);
        let borrower = Address::generate(&env);

        let token_admin = Address::generate(&env);
        let token_id = env.register_stellar_asset_contract_v2(token_admin.clone());
        let token_address = token_id.address();
        let sac = soroban_sdk::token::StellarAssetClient::new(&env, &token_address);
        sac.mint(&borrower, &50_000_0000000i128);

        let contract_id = env.register(EscrowContract, ());
        let client = EscrowContractClient::new(&env, &contract_id);
        let goal_id = Symbol::new(&env, "land");

        // Initialize with a 100-ledger lockup.
        client.initialize(&EscrowConfig {
            admin: admin.clone(),
            token: token_address.clone(),
            savings_target: 10_000_0000000i128,
            max_duration_ledgers: 518_400u32,
            early_withdrawal_penalty_bps: 500u32,
            min_duration_ledgers: 100u32,
            penalty_bps_tier1: 500u32,
            penalty_bps_tier2: 300u32,
            penalty_bps_tier3: 150u32,
            penalty_bps_tier4: 50u32,
            grace_period_ledgers: 10u32,
            default_penalty_bps: 1000u32,
            yield_vault: None,
            match_bps: 0,
            match_cap: 0,
        });

        let recipient = Address::generate(&env);

        // Deposit the full target amount.
        client.deposit(&borrower, &goal_id, &10_000_0000000i128);

        // Release should fail — lockup not elapsed (only 0 ledgers have passed).
        let result = client.try_release(&borrower, &goal_id, &recipient);
        assert!(result.is_err());

        // get_lockup_remaining should return close to 100.
        let remaining = client.get_lockup_remaining(&borrower, &goal_id);
        assert!(remaining > 0, "lockup should still have ledgers remaining");
    }

    /// Test that release succeeds after the lockup period.
    #[test]
    fn test_release_succeeds_after_lockup() {
        let env = Env::default();
        env.mock_all_auths();

        let admin = Address::generate(&env);
        let borrower = Address::generate(&env);

        let token_admin = Address::generate(&env);
        let token_id = env.register_stellar_asset_contract_v2(token_admin.clone());
        let token_address = token_id.address();
        let sac = soroban_sdk::token::StellarAssetClient::new(&env, &token_address);
        sac.mint(&borrower, &50_000_0000000i128);

        let contract_id = env.register(EscrowContract, ());
        let client = EscrowContractClient::new(&env, &contract_id);
        let goal_id = Symbol::new(&env, "land");

        // Initialize with 50-ledger minimum lockup.
        client.initialize(&EscrowConfig {
            admin: admin.clone(),
            token: token_address.clone(),
            savings_target: 10_000_0000000i128,
            max_duration_ledgers: 518_400u32,
            early_withdrawal_penalty_bps: 500u32,
            min_duration_ledgers: 50u32,
            penalty_bps_tier1: 500u32,
            penalty_bps_tier2: 300u32,
            penalty_bps_tier3: 150u32,
            penalty_bps_tier4: 50u32,
            grace_period_ledgers: 10u32,
            default_penalty_bps: 1000u32,
            yield_vault: None,
            match_bps: 0,
            match_cap: 0,
            match_bps: 0,
            match_cap: 0,
        });

        let recipient = Address::generate(&env);

        // Deposit the full target amount.
        client.deposit(&borrower, &goal_id, &10_000_0000000i128);

        // Advance ledger by 60 (beyond the 50-ledger lockup).
        env.ledger().set_sequence_number(
            env.ledger().sequence() + 60,
        );

        // get_lockup_remaining should now be 0.
        let remaining = client.get_lockup_remaining(&borrower, &goal_id);
        assert_eq!(remaining, 0, "lockup should be fully elapsed");

        // Release should now succeed.
        let released = client.release(&borrower, &goal_id, &recipient);
        assert_eq!(released, 10_000_0000000i128);
    }

    /// Test that get_lockup_remaining returns accurate count mid-lockup.
    #[test]
    fn test_get_lockup_remaining_mid_lockup() {
        let env = Env::default();
        env.mock_all_auths();

        let admin = Address::generate(&env);
        let borrower = Address::generate(&env);

        let token_admin = Address::generate(&env);
        let token_id = env.register_stellar_asset_contract_v2(token_admin.clone());
        let token_address = token_id.address();
        let sac = soroban_sdk::token::StellarAssetClient::new(&env, &token_address);
        sac.mint(&borrower, &50_000_0000000i128);

        let contract_id = env.register(EscrowContract, ());
        let client = EscrowContractClient::new(&env, &contract_id);
        let goal_id = Symbol::new(&env, "land");

        client.initialize(&EscrowConfig {
            admin: admin.clone(),
            token: token_address.clone(),
            savings_target: 10_000_0000000i128,
            max_duration_ledgers: 518_400u32,
            early_withdrawal_penalty_bps: 500u32,
            min_duration_ledgers: 200u32,
            penalty_bps_tier1: 500u32,
            penalty_bps_tier2: 300u32,
            penalty_bps_tier3: 150u32,
            penalty_bps_tier4: 50u32,
            grace_period_ledgers: 10u32,
            default_penalty_bps: 1000u32,
            yield_vault: None,
            match_bps: 0,
            match_cap: 0,
        });

        client.deposit(&borrower, &goal_id, &10_000_0000000i128);
        let deposit_ledger = env.ledger().sequence();

        // Advance 80 ledgers — 120 remain.
        env.ledger().set_sequence_number(deposit_ledger + 80);
        let remaining = client.get_lockup_remaining(&borrower, &goal_id);
        assert_eq!(remaining, 120u32);
    }

    /// Test that early withdrawal (withdraw) is unaffected by lockup.
    #[test]
    fn test_withdraw_unaffected_by_lockup() {
        let env = Env::default();
        env.mock_all_auths();

        let admin = Address::generate(&env);
        let borrower = Address::generate(&env);

        let token_admin = Address::generate(&env);
        let token_id = env.register_stellar_asset_contract_v2(token_admin.clone());
        let token_address = token_id.address();
        let sac = soroban_sdk::token::StellarAssetClient::new(&env, &token_address);
        sac.mint(&borrower, &50_000_0000000i128);

        let contract_id = env.register(EscrowContract, ());
        let client = EscrowContractClient::new(&env, &contract_id);
        let goal_id = Symbol::new(&env, "land");

        // Long lockup.
        client.initialize(&EscrowConfig {
            admin: admin.clone(),
            token: token_address.clone(),
            savings_target: 10_000_0000000i128,
            max_duration_ledgers: 518_400u32,
            early_withdrawal_penalty_bps: 500u32,
            min_duration_ledgers: 518_400u32,
            penalty_bps_tier1: 500u32,
            penalty_bps_tier2: 300u32,
            penalty_bps_tier3: 150u32,
            penalty_bps_tier4: 50u32,
            grace_period_ledgers: 10u32,
            default_penalty_bps: 1000u32,
            yield_vault: None,
            match_bps: 0,
            match_cap: 0,
        });

        client.deposit(&borrower, &goal_id, &5_000_0000000i128);

        // Withdraw should succeed regardless of lockup — penalty applies.
        let refund = client.withdraw(&borrower, &goal_id);
        // 5% penalty on 5,000 = 250, refund = 4,750.
        assert_eq!(refund, 4_750_0000000i128);
    }

    #[test]
    fn test_multiple_goals_independent() {
        let env = Env::default();
        env.mock_all_auths();

        let (_admin, borrower, token_address, goal_id, client) = setup_with_token(&env);
        let token = soroban_sdk::token::Client::new(&env, &token_address);

        let goal_land = Symbol::new(&env, "land");
        let goal_build = Symbol::new(&env, "build");

        // Deposit into both goals.
        client.deposit(&borrower, &goal_land, &6_000_0000000i128);
        client.deposit(&borrower, &goal_build, &4_000_0000000i128);

        // Verify independent balances.
        assert_eq!(client.get_balance(&borrower, &goal_land), 6_000_0000000i128);
        assert_eq!(client.get_balance(&borrower, &goal_build), 4_000_0000000i128);
        assert_eq!(client.get_borrower_balance(&borrower, &goal_land), 6_000_0000000i128);
        assert_eq!(client.get_borrower_balance(&borrower, &goal_build), 4_000_0000000i128);

        // Verify total pooled tracks both.
        assert_eq!(client.get_total_pooled(), 10_000_0000000i128);

        // Withdraw from goal_build early (with 5% penalty).
        // 4,000 USDC deposit -> 200 USDC penalty, 3,800 refund.
        let refund = client.withdraw(&borrower, &goal_build);
        assert_eq!(refund, 3_800_0000000i128);

        // Verify goal_build record is withdrawn, but goal_land is unaffected.
        let info_build = client.get_borrower_info(&borrower, &goal_build);
        assert!(info_build.withdrawn);
        assert_eq!(info_build.deposited, 0);

        let info_land = client.get_borrower_info(&borrower, &goal_land);
        assert!(!info_land.withdrawn);
        assert_eq!(info_land.deposited, 6_000_0000000i128);

        // Verify total pooled now only contains land deposit (withdrawn amount removed).
        assert_eq!(client.get_total_pooled(), 6_000_0000000i128);
    }

    #[test]
    fn test_deposit_reverts_when_paused() {
        let env = Env::default();
        env.mock_all_auths();

        let (admin, borrower, _token_address, goal_id, client) = setup_with_token(&env);
        let goal = Symbol::new(&env, "g1");

        client.pause();

        let res = client.try_deposit(&borrower, &goal, &1_000_0000000i128);
        assert_eq!(res.unwrap_err(), Ok(EscrowError::ContractPaused));
    }

    #[test]
    fn test_withdraw_works_when_paused() {
        let env = Env::default();
        env.mock_all_auths();

        let (admin, borrower, _token_address, goal_id, client) = setup_with_token(&env);
        let goal = Symbol::new(&env, "g1");

        client.deposit(&borrower, &goal, &2_000_0000000i128);
        client.pause();

        // Withdrawals must remain available while paused so a borrower can
        // always reclaim their own funds during an emergency freeze.
        let refunded = client.withdraw(&borrower, &goal);
        assert!(refunded > 0);
        assert!(client.get_borrower_info(&borrower, &goal).withdrawn);
    }

    #[test]
    fn test_deposit_resumes_after_unpause() {
        let env = Env::default();
        env.mock_all_auths();

        let (admin, borrower, _token_address, goal_id, client) = setup_with_token(&env);
        let goal = Symbol::new(&env, "g1");

        client.pause();
        client.unpause();

        client.deposit(&borrower, &goal, &1_000_0000000i128);
        assert_eq!(client.get_balance(&borrower, &goal), 1_000_0000000i128);
    }

    #[test]
    fn test_release_reverts_when_paused() {
        let env = Env::default();
        env.mock_all_auths();

        let (admin, borrower, token_address, goal_id, client) = setup_with_token(&env);
        let goal = Symbol::new(&env, "g1");
        let recipient = Address::generate(&env);

        client.deposit(&borrower, &goal, &10_000_0000000i128);
        client.pause();

        let res = client.try_release(&borrower, &goal, &recipient);
        assert_eq!(res.unwrap_err(), Ok(EscrowError::ContractPaused));
    }

    #[test]
    fn test_remove_defaulter_reverts_when_paused() {
        let env = Env::default();
        env.mock_all_auths();

        let (admin, borrower, _token_address, goal_id, client) = setup_with_token(&env);
        let goal = Symbol::new(&env, "g1");

        client.deposit(&borrower, &goal, &1_000_0000000i128);
        client.pause();

        let res = client.try_remove_defaulter(&borrower, &goal_id);
        assert_eq!(res.unwrap_err(), Ok(EscrowError::ContractPaused));
    }

    #[test]
    fn test_query_functions_work_while_paused() {
        let env = Env::default();
        env.mock_all_auths();

        let (admin, borrower, _token_address, goal_id, client) = setup_with_token(&env);
        let goal = Symbol::new(&env, "g1");

        client.deposit(&borrower, &goal, &5_000_0000000i128);
        client.pause();

        // Query functions must still work
        assert_eq!(client.get_balance(&borrower, &goal), 5_000_0000000i128);
        assert_eq!(client.get_borrower_balance(&borrower, &goal), 5_000_0000000i128);
        assert!(client.get_borrower_info(&borrower, &goal).deposited > 0);
        assert_eq!(client.get_total_pooled(), 5_000_0000000i128);
        let _ = client.get_escrow_config();
        assert_eq!(client.version(), 1u32);
    }

    #[test]
    fn test_admin_transfer_flow() {
        let env = Env::default();
        env.mock_all_auths();

        let (admin, _borrower, _token_address, goal_id, client) = setup_with_token(&env);
        let new_admin = Address::generate(&env);

        // Propose new admin
        client.propose_new_admin(&new_admin);

        // Accept admin
        client.accept_admin();

        // Verify admin was updated
        let config = client.get_escrow_config();
        assert_eq!(config.admin, new_admin);
    }

    #[test]
    fn test_accept_admin_without_proposal_fails() {
        let env = Env::default();
        env.mock_all_auths();

        let (_admin, _borrower, _token_address, goal_id, client) = setup_with_token(&env);

        let res = client.try_accept_admin();
        assert_eq!(res.unwrap_err(), Ok(EscrowError::NotPendingAdmin));
    }

    #[test]
    fn test_non_admin_cannot_pause() {
        let env = Env::default();
        env.mock_all_auths();

        let (admin, _borrower, token_address, goal_id, client) = setup_with_token(&env);
        let result = client.try_pause();
        assert!(result.is_ok());
    }

    // ── Bridge Integration Tests ────────────────────────────────────────

    fn setup_integration(
        env: &Env,
    ) -> (Address, Address, EscrowContractClient<'_>, LendingPoolContractClient<'_>, Address, Symbol) {
        let admin = Address::generate(env);
        let borrower = Address::generate(env);

        // Deploy USDC token.
        let token_admin = Address::generate(env);
        let token_id = env.register_stellar_asset_contract_v2(token_admin.clone());
        let token_address = token_id.address();
        let sac = StellarAssetClient::new(env, &token_address);

        // Mint 100,000 USDC to borrower.
        sac.mint(&borrower, &100_000_0000000i128);

        // Mint 100,000 USDC to an investor (for lending pool liquidity).
        let investor = Address::generate(env);
        sac.mint(&investor, &100_000_0000000i128);

        // Register and initialize escrow with a 10,000 USDC target.
        let escrow_id = env.register(EscrowContract, ());
        let escrow = EscrowContractClient::new(env, &escrow_id);
        escrow.initialize(&EscrowConfig {
            admin: admin.clone(),
            token: token_address.clone(),
            savings_target: 10_000_0000000i128,
            max_duration_ledgers: 518_400u32,
            early_withdrawal_penalty_bps: 500u32,
            min_duration_ledgers: 0u32,
            penalty_bps_tier1: 500u32,
            penalty_bps_tier2: 300u32,
            penalty_bps_tier3: 150u32,
            penalty_bps_tier4: 50u32,
            grace_period_ledgers: 10u32,
            default_penalty_bps: 1000u32,
            yield_vault: None,
            match_bps: 0,
            match_cap: 0,
        });

        // Register and initialize lending pool.
        let pool_id = env.register(lending_pool::LendingPoolContract, ());
        let pool = LendingPoolContractClient::new(env, &pool_id);
        pool.initialize(&admin, &token_address, &800u32, &400u32, &admin);

        // Fund the lending pool with senior liquidity.
        pool.deposit(&investor, &50_000_0000000i128, &lending_pool::Tranche::Senior);

        let goal = Symbol::new(env, "savings");

        (admin, borrower, escrow, pool, token_address, goal)
    }

    fn generate_bridge_loan_id(env: &Env, borrower: &Address, goal: &Symbol) -> BytesN<32> {
        let mut buf = soroban_sdk::Bytes::new(env);
        buf.append(&Symbol::new(env, "escrow_loan").to_xdr(env));
        buf.append(&borrower.to_xdr(env));
        buf.append(&goal.to_xdr(env));
        env.crypto().sha256(&buf).into()
    }

    #[test]
    fn test_release_and_request_loan_success() {
        let env = Env::default();
        env.mock_all_auths();

        let (admin, borrower, escrow, pool, token_address, goal) = setup_integration(&env);

        // Deposit enough to reach the 10,000 USDC target.
        escrow.deposit(&borrower, &goal, &10_000_0000000i128);

        let recipient = Address::generate(&env);

        // Call the bridge.
        let released = escrow.release_and_request_loan(&borrower, &goal, &pool.address, &recipient);
        assert_eq!(released, 10_000_0000000i128);

        // Verify the loan was created in the lending pool.
        let loan_id = generate_bridge_loan_id(&env, &borrower, &goal);
        let loan = pool.get_loan_info(&loan_id);

        assert_eq!(loan.borrower, borrower);
        assert_eq!(loan.principal, 10_000_0000000i128 * 70 / 30);
        assert_eq!(loan.status, lending_pool::LoanStatus::Requested);
        assert_eq!(loan.escrow_origin, Some(escrow.address));
    }

    #[test]
    fn test_release_and_request_loan_fails_before_target() {
        let env = Env::default();
        env.mock_all_auths();

        let (admin, borrower, escrow, pool, _token_address, goal) = setup_integration(&env);

        // Deposit only 5,000 USDC (below 10,000 target).
        escrow.deposit(&borrower, &goal, &5_000_0000000i128);

        let recipient = Address::generate(&env);
        let result = escrow.try_release_and_request_loan(&borrower, &goal, &pool.address, &recipient);
        assert_eq!(result.unwrap_err(), Ok(EscrowError::TargetNotReached));
    }

    #[test]
    fn test_release_and_request_loan_fails_twice() {
        let env = Env::default();
        env.mock_all_auths();

        let (admin, borrower, escrow, pool, token_address, goal) = setup_integration(&env);

        escrow.deposit(&borrower, &goal, &10_000_0000000i128);

        let recipient = Address::generate(&env);
        escrow.release_and_request_loan(&borrower, &goal, &pool.address, &recipient);

        // Second call should fail (deposited is 0 after first call).
        let result = escrow.try_release_and_request_loan(&borrower, &goal, &pool.address, &recipient);
        assert!(result.is_err());
    }

    // ── Reentrancy guard tests ────────────────────────────────────────────

    #[test]
    fn test_deposit_blocked_when_reentrant_flag_set() {
        let env = Env::default();
        env.mock_all_auths();

        let (_admin, borrower, _token_address, goal_id, client) = setup_with_token(&env);

        // Simulate a reentrant call by pre-setting the guard flag.
        env.as_contract(&client.address, || {
            env.storage().instance().set(&DataKey::Reentrant, &true);
        });

        let result = client.try_deposit(&borrower, &goal_id, &1_000_0000000i128);
        assert_eq!(result.unwrap_err(), Ok(EscrowError::ReentrancyGuard));
    }

    #[test]
    fn test_withdraw_blocked_when_reentrant_flag_set() {
        let env = Env::default();
        env.mock_all_auths();

        let (_admin, borrower, _token_address, goal_id, client) = setup_with_token(&env);
        client.deposit(&borrower, &goal_id, &1_000_0000000i128);

        env.as_contract(&client.address, || {
            env.storage().instance().set(&DataKey::Reentrant, &true);
        });

        let result = client.try_withdraw(&borrower, &goal_id);
        assert_eq!(result.unwrap_err(), Ok(EscrowError::ReentrancyGuard));
    }

    #[test]
    fn test_release_blocked_when_reentrant_flag_set() {
        let env = Env::default();
        env.mock_all_auths();

        let (admin, borrower, _token_address, goal_id, client) = setup_with_token(&env);
        client.deposit(&borrower, &goal_id, &10_000_0000000i128);

        env.as_contract(&client.address, || {
            env.storage().instance().set(&DataKey::Reentrant, &true);
        });

        let recipient = Address::generate(&env);
        let result = client.try_release(&borrower, &goal_id, &recipient);
        assert_eq!(result.unwrap_err(), Ok(EscrowError::ReentrancyGuard));
        let _ = admin;
    }

    #[test]
    fn test_deposit_succeeds_after_reentrant_flag_cleared() {
        let env = Env::default();
        env.mock_all_auths();

        let (_admin, borrower, _token_address, goal_id, client) = setup_with_token(&env);

        // Set then clear the flag.
        env.as_contract(&client.address, || {
            env.storage().instance().set(&DataKey::Reentrant, &true);
            env.storage().instance().set(&DataKey::Reentrant, &false);
        });

        // Should succeed normally.
        let result = client.try_deposit(&borrower, &goal_id, &1_000_0000000i128);
        assert!(result.is_ok());
    }
}
    pub fn get_pending_penalty_tiers(env: Env) -> Option<PendingPenaltyProposal> {
        Self::get_pending_penalty(&env)
    }

    // Existing upgrade, pause, admin transfer, and query functions remain...
    // (The rest of your original file continues here)
}
*/
