// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

//! Attested funding-source tag on escrow deposits (#1088).
//!
//! `deposit_with_source` takes a tag from a fixed list, runs the ordinary
//! `deposit`, then stores the tag under the deposit's sequence number and puts
//! it in an event. The tag is informational only: no disbursement or refund
//! path reads it, mirroring the loan purpose category.

use crate::errors::EscrowError;
use crate::events::emit_event;
use crate::{EscrowContract, EscrowContractArgs, EscrowContractClient};
use soroban_sdk::{contractimpl, contracttype, Address, Env, Symbol};

/// Where the deposited funds are attested to come from.
#[contracttype]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub enum FundingSource {
    Salary = 0,
    Remittance = 1,
    Savings = 2,
    Gift = 3,
    Business = 4,
}

impl FundingSource {
    pub fn from_u32(tag: u32) -> Option<Self> {
        match tag {
            0 => Some(Self::Salary),
            1 => Some(Self::Remittance),
            2 => Some(Self::Savings),
            3 => Some(Self::Gift),
            4 => Some(Self::Business),
            _ => None,
        }
    }
}

#[contracttype]
#[derive(Clone)]
pub enum FundingSourceKey {
    /// Number of tagged deposits for a borrower's goal.
    TaggedDepositCount(Address, Symbol),
    /// Tag of one tagged deposit, by sequence number. Written once.
    DepositSource(Address, Symbol, u32),
}

#[contractimpl]
impl EscrowContract {
    /// Deposit with a required funding-source tag. An unrecognized tag is
    /// rejected before any funds move.
    pub fn deposit_with_source(
        env: Env,
        borrower: Address,
        goal_id: Symbol,
        amount: i128,
        source: u32,
    ) -> Result<u32, EscrowError> {
        let tag = FundingSource::from_u32(source).ok_or(EscrowError::InvalidAttestation)?;
        Self::deposit(env.clone(), borrower.clone(), goal_id.clone(), amount)?;

        let count_key = FundingSourceKey::TaggedDepositCount(borrower.clone(), goal_id.clone());
        let seq: u32 = env.storage().persistent().get(&count_key).unwrap_or(0);
        env.storage().persistent().set(&count_key, &(seq + 1));
        env.storage().persistent().set(
            &FundingSourceKey::DepositSource(borrower.clone(), goal_id.clone(), seq),
            &tag,
        );
        emit_event(
            &env,
            1,
            (Symbol::new(&env, "deposit_source"), borrower, goal_id),
            (seq, amount, tag as u32),
        );
        Ok(seq)
    }

    /// The funding-source tag of a tagged deposit, by sequence number.
    pub fn get_deposit_source(
        env: Env,
        borrower: Address,
        goal_id: Symbol,
        seq: u32,
    ) -> Option<FundingSource> {
        env.storage()
            .persistent()
            .get(&FundingSourceKey::DepositSource(borrower, goal_id, seq))
    }
}
