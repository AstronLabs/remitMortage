// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

//! On-chain referral credit for investors who bring in new deposits (#1082).
//!
//! An investor names a referrer on deposit. A self-referral is rejected.
//! Whenever the referred investor claims yield, the referrer is paid a
//! configured percentage of that same claim, from the pool's own liquidity
//! (not from the referred investor's payout) — the referral is a protocol
//! cost, never a cut taken out of what the referred investor earned.

use crate::errors::PoolError;
use crate::events::emit_event;
use crate::types::DataKey;
use crate::{LendingPoolContract, LendingPoolContractArgs, LendingPoolContractClient};
use soroban_sdk::{contractimpl, contracttype, Address, Env, Symbol};

const BPS: i128 = 10_000;

#[contracttype]
#[derive(Clone)]
pub enum ReferralKey {
    /// Share of a referred investor's claimed yield paid to their referrer, in bps.
    ReferralBps,
    /// The referrer an investor named on their first referred deposit, if any.
    Referrer(Address),
}

#[contractimpl]
impl LendingPoolContract {
    /// Configure the referral credit in basis points (`0..=10_000`). Admin-only.
    pub fn set_referral_bps(env: Env, bps: u32) -> Result<(), PoolError> {
        let config = Self::read_config(&env)?;
        Self::authorize_admin_action(&env, &config.admin, "set_referral_bps");
        if bps as i128 > BPS {
            return Err(PoolError::InvalidAmount);
        }
        env.storage().instance().set(&ReferralKey::ReferralBps, &bps);
        emit_event(&env, 1, (Symbol::new(&env, "referral_bps_set"),), bps);
        Ok(())
    }

    /// The configured referral credit in basis points.
    pub fn get_referral_bps(env: Env) -> u32 {
        env.storage().instance().get(&ReferralKey::ReferralBps).unwrap_or(0)
    }

    /// Name `referrer` for `investor`'s deposits, going forward. Rejects a
    /// self-referral. Call alongside `deposit`/`deposit_with_cap` for a
    /// referred deposit; a later call for the same investor is a no-op if
    /// the referrer is unchanged, and otherwise replaces it.
    pub fn set_referrer(env: Env, investor: Address, referrer: Address) -> Result<(), PoolError> {
        investor.require_auth();
        if referrer == investor {
            return Err(PoolError::InvalidAmount);
        }
        env.storage()
            .instance()
            .set(&ReferralKey::Referrer(investor.clone()), &referrer);
        emit_event(&env, 1, (Symbol::new(&env, "referrer_set"), investor), referrer);
        Ok(())
    }

    /// The referrer named for `investor`, if any.
    pub fn get_referrer(env: Env, investor: Address) -> Option<Address> {
        env.storage().instance().get(&ReferralKey::Referrer(investor))
    }

    /// `claim_yield`, plus crediting the investor's referrer (if any) the
    /// configured percentage of this same claim, paid from pool liquidity
    /// rather than deducted from the investor's payout.
    pub fn claim_yield_with_referral(env: Env, investor: Address) -> Result<i128, PoolError> {
        let claimed = Self::claim_yield(env.clone(), investor.clone())?;
        if claimed <= 0 {
            return Ok(claimed);
        }
        let referrer: Option<Address> = env
            .storage()
            .instance()
            .get(&ReferralKey::Referrer(investor.clone()));
        let Some(referrer) = referrer else {
            return Ok(claimed);
        };
        let bps = Self::get_referral_bps(env.clone()) as i128;
        let credit = (claimed * bps) / BPS;
        if credit > 0 {
            let config = Self::read_config(&env)?;
            let liquidity = Self::read_total_liquidity(&env) - credit;
            env.storage().instance().set(&DataKey::TotalLiquidity, &liquidity);
            Self::token_client(&env, &config.token).transfer(
                &env.current_contract_address(),
                &referrer,
                &credit,
            );
            emit_event(
                &env,
                1,
                (Symbol::new(&env, "referral_credit"), investor, referrer),
                credit,
            );
        }
        Ok(claimed)
    }
}
