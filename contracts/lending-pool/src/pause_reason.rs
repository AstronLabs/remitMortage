// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

//! A required reason code on every admin pause (#1083).
//!
//! `pause_with_reason` does everything `pause` does, plus records why: a
//! fixed enum, stored under its own key so it survives `unpause` and stays
//! readable afterward. An unrecognized reason is rejected before anything
//! else changes.

use crate::errors::PoolError;
use crate::events::emit_event;
use crate::{LendingPoolContract, LendingPoolContractArgs, LendingPoolContractClient};
use soroban_sdk::{contractimpl, contracttype, Env, Symbol};

#[contracttype]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub enum PauseReason {
    SecurityIncident = 0,
    PlannedMaintenance = 1,
    OracleFailure = 2,
    RegulatoryHold = 3,
    Other = 4,
}

impl PauseReason {
    pub fn from_u32(code: u32) -> Option<Self> {
        match code {
            0 => Some(Self::SecurityIncident),
            1 => Some(Self::PlannedMaintenance),
            2 => Some(Self::OracleFailure),
            3 => Some(Self::RegulatoryHold),
            4 => Some(Self::Other),
            _ => None,
        }
    }
}

#[contracttype]
#[derive(Clone)]
pub enum PauseReasonKey {
    /// The most recent pause's reason. Never cleared by `unpause`.
    LastPauseReason,
}

#[contractimpl]
impl LendingPoolContract {
    /// Halt all state-mutating operations, same as `pause`, but requiring a
    /// recognized reason code. Admin-only.
    pub fn pause_with_reason(env: Env, reason: u32) -> Result<(), PoolError> {
        let code = PauseReason::from_u32(reason).ok_or(PoolError::InvalidAmount)?;
        Self::pause(env.clone())?;
        env.storage().instance().set(&PauseReasonKey::LastPauseReason, &code);
        emit_event(&env, 1, (Symbol::new(&env, "pause_reason"),), code as u32);
        Ok(())
    }

    /// The most recent pause's reason code, readable even once unpaused.
    /// `None` if the pool was never paused through `pause_with_reason`.
    pub fn get_last_pause_reason(env: Env) -> Option<PauseReason> {
        env.storage().instance().get(&PauseReasonKey::LastPauseReason)
    }
}
