// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

//! Minimum liquidity reserve the pool keeps unlent (#1086).
//!
//! The admin sets a share of pool liquidity, in basis points, that loan
//! origination may not dip into. Only origination checks it: withdrawals and
//! repayments never read it, so they are never blocked by the reserve.

use crate::errors::PoolError;
use crate::events::emit_event;
use crate::{LendingPoolContract, LendingPoolContractArgs, LendingPoolContractClient};
use soroban_sdk::{contractimpl, contracttype, Env, Symbol};

const BPS: i128 = 10_000;

#[contracttype]
#[derive(Clone)]
pub enum ReserveKey {
    /// Minimum share of pool liquidity, in bps, that must stay unlent.
    MinLiquidityReserveBps,
}

pub(crate) fn read_min_reserve_bps(env: &Env) -> u32 {
    env.storage()
        .instance()
        .get(&ReserveKey::MinLiquidityReserveBps)
        .unwrap_or(0)
}

/// Reject an origination of `principal` that would leave less than the
/// configured reserve unlent.
pub(crate) fn check_reserve(
    env: &Env,
    liquidity: i128,
    active_commitments: i128,
    principal: i128,
) -> Result<(), PoolError> {
    let bps = read_min_reserve_bps(env) as i128;
    if bps == 0 {
        return Ok(());
    }
    let required = liquidity.saturating_mul(bps) / BPS;
    let unlent_after = liquidity - active_commitments - principal;
    if unlent_after < required {
        return Err(PoolError::InsufficientLiquidity);
    }
    Ok(())
}

#[contractimpl]
impl LendingPoolContract {
    /// Set the minimum liquidity reserve in basis points (`0..=10_000`,
    /// `0` disables it). Applies to originations from now on. Admin-only.
    pub fn set_min_liquidity_reserve(env: Env, reserve_bps: u32) -> Result<(), PoolError> {
        let config = Self::read_config(&env)?;
        Self::authorize_admin_action(&env, &config.admin, "set_min_liquidity_reserve");
        if reserve_bps as i128 > BPS {
            return Err(PoolError::InvalidAmount);
        }
        env.storage()
            .instance()
            .set(&ReserveKey::MinLiquidityReserveBps, &reserve_bps);
        emit_event(&env, 1, (Symbol::new(&env, "reserve_set"),), reserve_bps);
        Ok(())
    }

    /// The configured minimum liquidity reserve in basis points.
    pub fn get_min_liquidity_reserve(env: Env) -> u32 {
        read_min_reserve_bps(&env)
    }
}
