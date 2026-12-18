// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

//! Cap on the fee a transferred loan's new servicer may charge (#1081).
//!
//! The cap is admin-configured as extra basis points on top of the loan's
//! *original* `interest_rate_bps` — fixed at approval and never itself
//! changed by a servicing transfer — so a chain of transfers can't creep the
//! allowance up by comparing each new fee only to the last one.

use crate::errors::PoolError;
use crate::events::emit_event;
use crate::{LendingPoolContract, LendingPoolContractArgs, LendingPoolContractClient};
use soroban_sdk::{contractimpl, contracttype, Address, BytesN, Env, Symbol};

#[contracttype]
#[derive(Clone)]
pub enum ServicingKey {
    /// Extra basis points, over the loan's original interest rate, a new
    /// servicer's fee may not exceed.
    MaxServicingFeeIncreaseBps,
    /// The loan's current servicer, if a transfer has been finalized.
    Servicer(BytesN<32>),
    /// The current servicer's fee in basis points.
    ServicerFeeBps(BytesN<32>),
}

#[contractimpl]
impl LendingPoolContract {
    /// Configure the servicing-fee cap, in basis points over a loan's
    /// original interest rate. Admin-only.
    pub fn set_max_servicing_fee_increase(env: Env, bps: u32) -> Result<(), PoolError> {
        let config = Self::read_config(&env)?;
        Self::authorize_admin_action(&env, &config.admin, "set_max_servicing_fee_increase");
        env.storage()
            .instance()
            .set(&ServicingKey::MaxServicingFeeIncreaseBps, &bps);
        emit_event(&env, 1, (Symbol::new(&env, "svc_fee_cap_set"),), bps);
        Ok(())
    }

    /// The configured servicing-fee cap, in basis points over a loan's
    /// original interest rate.
    pub fn get_max_servicing_fee_increase(env: Env) -> u32 {
        env.storage()
            .instance()
            .get(&ServicingKey::MaxServicingFeeIncreaseBps)
            .unwrap_or(0)
    }

    /// Finalize a servicing transfer, rejecting it if the new servicer's fee
    /// exceeds the cap evaluated against the loan's *original* terms (not
    /// whatever the current servicer charges). Admin-only.
    pub fn transfer_servicing(
        env: Env,
        loan_id: BytesN<32>,
        new_servicer: Address,
        fee_bps: u32,
    ) -> Result<(), PoolError> {
        let config = Self::read_config(&env)?;
        Self::authorize_admin_action(&env, &config.admin, "transfer_servicing");

        let loan = Self::read_loan(&env, &loan_id)?;
        let max_increase = Self::get_max_servicing_fee_increase(env.clone());
        let cap = loan.interest_rate_bps.saturating_add(max_increase);
        if fee_bps > cap {
            return Err(PoolError::InvalidAmount);
        }

        env.storage()
            .instance()
            .set(&ServicingKey::Servicer(loan_id.clone()), &new_servicer);
        env.storage()
            .instance()
            .set(&ServicingKey::ServicerFeeBps(loan_id.clone()), &fee_bps);
        emit_event(
            &env,
            1,
            (Symbol::new(&env, "servicing_xfer"), loan_id),
            (new_servicer, fee_bps),
        );
        Ok(())
    }

    /// The loan's current servicer, if a transfer has ever been finalized.
    pub fn get_servicer(env: Env, loan_id: BytesN<32>) -> Option<Address> {
        env.storage().instance().get(&ServicingKey::Servicer(loan_id))
    }

    /// The current servicer's fee in basis points, if a transfer has ever
    /// been finalized.
    pub fn get_servicer_fee_bps(env: Env, loan_id: BytesN<32>) -> Option<u32> {
        env.storage().instance().get(&ServicingKey::ServicerFeeBps(loan_id))
    }
}
