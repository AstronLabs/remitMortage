// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

//! Dedicated first-loss reserve (#1164).
//!
//! The admin sets a share, in basis points, of every origination fee that
//! stays in the pool as a reserve instead of going to the treasury. When a
//! loan defaults, the reserve absorbs the unrecovered loss first, up to its
//! balance; only the remainder reaches the investor tranches.
//!
//! Reserve tokens stay in the pool contract but are never counted as pool
//! liquidity, so they cannot be lent out or withdrawn by investors.

use crate::errors::PoolError;
use crate::events::emit_event;
use crate::{LendingPoolContract, LendingPoolContractArgs, LendingPoolContractClient};
use soroban_sdk::{contractimpl, contracttype, Env, Symbol};

const BPS: i128 = 10_000;

#[contracttype]
#[derive(Clone)]
pub enum FirstLossReserveKey {
    /// Share of each origination fee, in bps, that funds the reserve.
    ShareBps,
    /// Current reserve balance in token stroops.
    Balance,
}

pub(crate) fn read_share_bps(env: &Env) -> u32 {
    env.storage()
        .instance()
        .get(&FirstLossReserveKey::ShareBps)
        .unwrap_or(0)
}

pub(crate) fn read_balance(env: &Env) -> i128 {
    env.storage()
        .instance()
        .get(&FirstLossReserveKey::Balance)
        .unwrap_or(0)
}

/// Splits an origination `fee` between the reserve and the treasury. Credits
/// the reserve with its share and returns the amount left for the treasury.
pub(crate) fn fund_from_fee(env: &Env, fee: i128) -> i128 {
    let bps = read_share_bps(env) as i128;
    if bps == 0 || fee <= 0 {
        return fee;
    }
    let share = fee.saturating_mul(bps) / BPS;
    if share == 0 {
        return fee;
    }
    let balance = read_balance(env).saturating_add(share);
    env.storage()
        .instance()
        .set(&FirstLossReserveKey::Balance, &balance);
    emit_event(
        env,
        1,
        (Symbol::new(env, "flr_funded"),),
        (share, balance),
    );
    fee - share
}

/// Applies the reserve to a default loss of `loss`, returning how much of it
/// the reserve absorbed (never more than its balance).
pub(crate) fn absorb_loss(env: &Env, loss: i128) -> i128 {
    let balance = read_balance(env);
    let absorbed = loss.min(balance);
    if absorbed <= 0 {
        return 0;
    }
    let remaining = balance - absorbed;
    env.storage()
        .instance()
        .set(&FirstLossReserveKey::Balance, &remaining);
    emit_event(
        env,
        1,
        (Symbol::new(env, "flr_absorbed"),),
        (absorbed, remaining),
    );
    absorbed
}

#[contractimpl]
impl LendingPoolContract {
    /// Set the share of each origination fee, in basis points (`0..=10_000`),
    /// that funds the first-loss reserve. `0` (the default) disables it.
    /// Applies to disbursements from now on. Admin-only.
    pub fn set_first_loss_reserve_share(env: Env, share_bps: u32) -> Result<(), PoolError> {
        let config = Self::read_config(&env)?;
        Self::authorize_admin_action(&env, &config.admin, "set_first_loss_reserve_share");
        if share_bps as i128 > BPS {
            return Err(PoolError::InvalidAmount);
        }
        env.storage()
            .instance()
            .set(&FirstLossReserveKey::ShareBps, &share_bps);
        emit_event(&env, 1, (Symbol::new(&env, "flr_share_set"),), share_bps);
        Ok(())
    }

    /// The configured share of each origination fee that funds the reserve,
    /// in basis points.
    pub fn get_first_loss_reserve_share(env: Env) -> u32 {
        read_share_bps(&env)
    }

    /// The first-loss reserve's current balance in token stroops.
    pub fn get_first_loss_reserve(env: Env) -> i128 {
        read_balance(&env)
    }
}
