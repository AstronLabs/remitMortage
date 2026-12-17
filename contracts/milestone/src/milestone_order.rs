// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

//! Admin reordering of a loan's unreached milestones (#1085).
//!
//! The order is a list of proposal ids stored per loan. Only milestones still
//! `Proposed` or `Rejected` (not yet reached) may change position; any other
//! milestone must keep its index. Records, amounts and balances are never
//! touched, so a reorder cannot lose progress.

use crate::errors::MilestoneError;
use crate::types::{DataKey, MilestoneStatus};
use crate::{MilestoneContract, MilestoneContractArgs, MilestoneContractClient};
use soroban_sdk::{contractimpl, symbol_short, BytesN, Env, Vec};

fn is_unreached(status: &MilestoneStatus) -> bool {
    matches!(status, MilestoneStatus::Proposed | MilestoneStatus::Rejected)
}

#[contractimpl]
impl MilestoneContract {
    /// Set the order of a loan's milestones. The first call records an order;
    /// later calls may only move milestones that have not been reached.
    pub fn set_milestone_order(
        env: Env,
        loan_id: BytesN<32>,
        order: Vec<BytesN<32>>,
    ) -> Result<(), MilestoneError> {
        let config = Self::read_config(&env)?;
        config.admin.require_auth();

        // Every id must be a milestone of this loan, listed once.
        for (i, id) in order.iter().enumerate() {
            let record = Self::read_milestone(&env, &id)?;
            if record.loan_id != loan_id {
                return Err(MilestoneError::InvalidMilestoneOrder);
            }
            for later in order.iter().skip(i + 1) {
                if later == id {
                    return Err(MilestoneError::InvalidMilestoneOrder);
                }
            }
        }

        let key = DataKey::MilestoneOrder(loan_id.clone());
        if let Some(current) = env.storage().persistent().get::<_, Vec<BytesN<32>>>(&key) {
            if current.len() != order.len() {
                return Err(MilestoneError::InvalidMilestoneOrder);
            }
            for (i, id) in current.iter().enumerate() {
                if !order.contains(&id) {
                    return Err(MilestoneError::InvalidMilestoneOrder);
                }
                let record = Self::read_milestone(&env, &id)?;
                if !is_unreached(&record.status) && order.get(i as u32) != Some(id.clone()) {
                    return Err(MilestoneError::MilestoneOrderLocked);
                }
            }
        }

        env.storage().persistent().set(&key, &order);
        env.events()
            .publish((symbol_short!("ms_order"), loan_id), order.len());
        Ok(())
    }

    /// The stored milestone order for a loan; empty if none was set.
    pub fn get_milestone_order(env: Env, loan_id: BytesN<32>) -> Vec<BytesN<32>> {
        env.storage()
            .persistent()
            .get(&DataKey::MilestoneOrder(loan_id))
            .unwrap_or(Vec::new(&env))
    }
}
