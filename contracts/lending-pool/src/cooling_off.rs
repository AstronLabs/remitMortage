// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

//! Cooling-off period on an investor's first-ever deposit (#1087).
//!
//! When the admin sets a window, an address's first deposit is recorded and can
//! be cancelled within that many ledgers for a full refund: no withdrawal fee
//! and no yield adjustment. Every later deposit is final, as before.

use crate::errors::PoolError;
use crate::events::emit_event;
use crate::types::{DataKey, Tranche};
use crate::{LendingPoolContract, LendingPoolContractArgs, LendingPoolContractClient};
use soroban_sdk::{contractimpl, contracttype, Address, Env, Symbol};

#[contracttype]
#[derive(Clone)]
pub enum CoolingOffKey {
    /// Cooling-off window in ledgers (0 disables it).
    CoolingOffLedgers,
    /// The recorded first deposit of an investor.
    FirstDeposit(Address),
}

#[contracttype]
#[derive(Clone, Debug, PartialEq)]
pub struct FirstDeposit {
    pub amount: i128,
    pub tranche: Tranche,
    /// Last ledger on which the deposit can still be cancelled.
    pub cancel_until: u32,
    pub cancelled: bool,
}

fn window(env: &Env) -> u32 {
    env.storage()
        .instance()
        .get(&CoolingOffKey::CoolingOffLedgers)
        .unwrap_or(0)
}

/// True when `investor` has never deposited and has no recorded first deposit.
pub(crate) fn is_first_deposit(env: &Env, investor: &Address) -> bool {
    !env.storage()
        .persistent()
        .has(&CoolingOffKey::FirstDeposit(investor.clone()))
        && LendingPoolContract::read_investor(env, investor).deposited == 0
}

pub(crate) fn record_first_deposit(env: &Env, investor: &Address, amount: i128, tranche: &Tranche) {
    let ledgers = window(env);
    let entry = FirstDeposit {
        amount,
        tranche: tranche.clone(),
        cancel_until: env.ledger().sequence().saturating_add(ledgers),
        // With no window configured the deposit is final straight away.
        cancelled: ledgers == 0,
    };
    env.storage()
        .persistent()
        .set(&CoolingOffKey::FirstDeposit(investor.clone()), &entry);
}

#[contractimpl]
impl LendingPoolContract {
    /// Set the first-deposit cooling-off window in ledgers. Admin-only.
    pub fn set_cooling_off_ledgers(env: Env, ledgers: u32) -> Result<(), PoolError> {
        let config = Self::read_config(&env)?;
        Self::authorize_admin_action(&env, &config.admin, "set_cooling_off_ledgers");
        env.storage()
            .instance()
            .set(&CoolingOffKey::CoolingOffLedgers, &ledgers);
        emit_event(&env, 1, (Symbol::new(&env, "cool_off_set"),), ledgers);
        Ok(())
    }

    /// The recorded first deposit of `investor`, if any.
    pub fn get_first_deposit(env: Env, investor: Address) -> Option<FirstDeposit> {
        env.storage()
            .persistent()
            .get(&CoolingOffKey::FirstDeposit(investor))
    }

    /// Cancel the first-ever deposit within the cooling-off window and get the
    /// full amount back, with no fee or yield adjustment.
    pub fn cancel_first_deposit(env: Env, investor: Address) -> Result<(), PoolError> {
        investor.require_auth();
        let key = CoolingOffKey::FirstDeposit(investor.clone());
        let mut entry: FirstDeposit = env
            .storage()
            .persistent()
            .get(&key)
            .ok_or(PoolError::InvalidAmount)?;
        if entry.cancelled || env.ledger().sequence() > entry.cancel_until {
            return Err(PoolError::LockupPeriodActive);
        }
        let amount = entry.amount;

        let mut record = Self::read_investor(&env, &investor);
        let debt = Self::read_debt_balance(&env, &investor, &entry.tranche);
        if record.deposited < amount || debt < amount {
            return Err(PoolError::InsufficientBalance);
        }
        let liquidity = Self::read_total_liquidity(&env);
        if liquidity - Self::read_active_commitments(&env) < amount {
            return Err(PoolError::InsufficientLiquidity);
        }

        let mut info = Self::read_tranche_info(&env, &entry.tranche);
        info.total_deposited = info.total_deposited.saturating_sub(amount);
        Self::set_tranche_info(&env, &entry.tranche, &info);
        Self::set_debt_balance(&env, &investor, &entry.tranche, debt - amount);
        let supply = Self::read_debt_total_supply(&env, &entry.tranche);
        Self::set_debt_total_supply(&env, &entry.tranche, supply.saturating_sub(amount));

        record.deposited -= amount;
        crate::cost_basis::consume_fifo(&env, &investor, amount);
        Self::set_investor(&env, &investor, &record);
        env.storage()
            .instance()
            .set(&DataKey::TotalLiquidity, &(liquidity - amount));
        let total = Self::read_total_deposited(&env) - amount;
        env.storage().instance().set(&DataKey::TotalDeposited, &total);

        entry.cancelled = true;
        env.storage().persistent().set(&key, &entry);

        let config = Self::read_config(&env)?;
        Self::token_client(&env, &config.token).transfer(
            &env.current_contract_address(),
            &investor,
            &amount,
        );
        emit_event(&env, 1, (Symbol::new(&env, "first_dep_cxl"), investor), amount);
        Ok(())
    }
}
