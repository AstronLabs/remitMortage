// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

//! Base borrow rate pegged to an external benchmark rate feed (#1152).
//!
//! When the admin configures a benchmark oracle, the base borrow rate is the
//! benchmark plus an admin-set spread, computed each time the rate is read
//! so nothing stale is ever stored. The oracle must expose the same
//! `get_price() -> i128` interface as the collateral price oracle, with the
//! value read as a rate in basis points.
//!
//! The freshness check is the one the collateral price path uses
//! (`fresh_price_from`): a feed that is stale, halted or unset falls back to
//! the last-known manual rate (`PoolConfig::interest_rate_bps`) rather than
//! blocking the read.

use crate::errors::PoolError;
use crate::events::emit_event;
use crate::{LendingPoolContract, LendingPoolContractArgs, LendingPoolContractClient};
use soroban_sdk::{contractimpl, contracttype, Address, Env, Symbol};

#[contracttype]
#[derive(Clone)]
pub enum BenchmarkKey {
    /// Oracle publishing the benchmark rate, in bps.
    BenchmarkOracle,
    /// Spread in bps added on top of the benchmark.
    BenchmarkSpreadBps,
}

fn spread(env: &Env) -> u32 {
    env.storage()
        .instance()
        .get(&BenchmarkKey::BenchmarkSpreadBps)
        .unwrap_or(0)
}

impl LendingPoolContract {
    /// The base borrow rate right now: benchmark plus spread while the feed
    /// is fresh, otherwise the last-known manual rate.
    pub(crate) fn base_borrow_rate(env: &Env) -> Result<u32, PoolError> {
        let manual = Self::read_config(env)?.interest_rate_bps;
        let Some(oracle) = env
            .storage()
            .instance()
            .get::<_, Address>(&BenchmarkKey::BenchmarkOracle)
        else {
            return Ok(manual);
        };
        let benchmark = Self::fresh_price_from(env, &oracle).and_then(|b| u32::try_from(b).ok());
        Ok(match benchmark {
            Some(b) => b.saturating_add(spread(env)),
            None => manual,
        })
    }
}

#[contractimpl]
impl LendingPoolContract {
    /// Peg the base borrow rate to `oracle` plus `spread_bps`. Admin-only.
    pub fn set_benchmark_rate_oracle(
        env: Env,
        oracle: Address,
        spread_bps: u32,
    ) -> Result<(), PoolError> {
        let config = Self::read_config(&env)?;
        Self::authorize_admin_action(&env, &config.admin, "set_benchmark_rate_oracle");
        env.storage()
            .instance()
            .set(&BenchmarkKey::BenchmarkOracle, &oracle);
        env.storage()
            .instance()
            .set(&BenchmarkKey::BenchmarkSpreadBps, &spread_bps);
        emit_event(
            &env,
            1,
            (Symbol::new(&env, "benchmark_set"),),
            (oracle, spread_bps),
        );
        Ok(())
    }

    /// Change the spread over the benchmark. Takes effect on the next rate
    /// read. Admin-only.
    pub fn set_benchmark_spread(env: Env, spread_bps: u32) -> Result<(), PoolError> {
        let config = Self::read_config(&env)?;
        Self::authorize_admin_action(&env, &config.admin, "set_benchmark_spread");
        env.storage()
            .instance()
            .set(&BenchmarkKey::BenchmarkSpreadBps, &spread_bps);
        emit_event(
            &env,
            1,
            (Symbol::new(&env, "benchmark_spread"),),
            spread_bps,
        );
        Ok(())
    }

    /// Stop tracking the benchmark and go back to the manual rate. Admin-only.
    pub fn clear_benchmark_rate_oracle(env: Env) -> Result<(), PoolError> {
        let config = Self::read_config(&env)?;
        Self::authorize_admin_action(&env, &config.admin, "clear_benchmark_rate_oracle");
        env.storage()
            .instance()
            .remove(&BenchmarkKey::BenchmarkOracle);
        emit_event(&env, 1, (Symbol::new(&env, "benchmark_cleared"),), ());
        Ok(())
    }

    /// The configured benchmark oracle and spread, if an oracle is set.
    pub fn get_benchmark_rate_config(env: Env) -> Option<(Address, u32)> {
        env.storage()
            .instance()
            .get::<_, Address>(&BenchmarkKey::BenchmarkOracle)
            .map(|oracle| (oracle, spread(&env)))
    }

    /// The pool's base borrow rate in bps, computed fresh on every call.
    pub fn get_base_borrow_rate(env: Env) -> Result<u32, PoolError> {
        Self::base_borrow_rate(&env)
    }
}
