// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

//! Funding a goal in an accepted alternate asset (#1161).
//!
//! The admin lists assets accepted for deposits, mirroring the lending pool's
//! repayment-asset list. `deposit_with_asset` converts a contribution in a
//! listed, pegged asset into the escrow's base accounting unit at one-to-one
//! value (rescaled for token decimals, rounding down) and credits that amount
//! through the ordinary deposit path. An unlisted asset is rejected before any
//! token moves.
//!
//! The alternate asset itself is what the escrow receives; the base-unit
//! credit is accounting only, so the admin is expected to rebalance holdings.

use crate::errors::EscrowError;
use crate::events::emit_event;
use crate::token_utils::get_token_client;
use crate::{EscrowContract, EscrowContractArgs, EscrowContractClient};
use soroban_sdk::{contractimpl, contracttype, Address, Env, Symbol};

/// A listed deposit asset. Only a `pegged` asset is converted, one-to-one in
/// value, into the escrow's base unit; `decimals` rescales between the two
/// tokens' precisions.
#[contracttype]
#[derive(Clone, Debug, PartialEq)]
pub struct DepositAssetRecord {
    /// Admin has marked the asset as pegged one-to-one to the base unit.
    pub pegged: bool,
    /// The asset token's decimals, read when it was listed.
    pub decimals: u32,
}

#[contracttype]
#[derive(Clone)]
pub enum AssetDepositKey {
    /// Admin-listed deposit asset.
    DepositAsset(Address),
}

/// 10^exp, or `InvalidAmount` when it would overflow.
fn pow10(exp: u32) -> Result<i128, EscrowError> {
    if exp > 30 {
        return Err(EscrowError::InvalidAmount);
    }
    Ok(10i128.pow(exp))
}

/// Converts an amount of an asset with `asset_dec` decimals into the base
/// token's `base_dec` decimals at one-to-one value, rounding down.
pub(crate) fn to_base_units(
    amount: i128,
    asset_dec: u32,
    base_dec: u32,
) -> Result<i128, EscrowError> {
    if asset_dec >= base_dec {
        Ok(amount / pow10(asset_dec - base_dec)?)
    } else {
        amount
            .checked_mul(pow10(base_dec - asset_dec)?)
            .ok_or(EscrowError::InvalidAmount)
    }
}

/// Inverse of [`to_base_units`] for an amount that is an exact multiple of
/// the asset's precision.
pub(crate) fn from_base_units(
    amount: i128,
    asset_dec: u32,
    base_dec: u32,
) -> Result<i128, EscrowError> {
    if asset_dec >= base_dec {
        amount
            .checked_mul(pow10(asset_dec - base_dec)?)
            .ok_or(EscrowError::InvalidAmount)
    } else {
        Ok(amount / pow10(base_dec - asset_dec)?)
    }
}

#[contractimpl]
impl EscrowContract {
    /// Admin lists (or updates) an asset accepted for deposits. A listed asset
    /// that is not `pegged` is rejected at deposit because there is no rate to
    /// convert it.
    pub fn add_deposit_asset(env: Env, asset: Address, pegged: bool) -> Result<(), EscrowError> {
        let config = Self::get_config(&env)?;
        config.admin.require_auth();

        let decimals = get_token_client(&env, &asset).decimals();
        env.storage().persistent().set(
            &AssetDepositKey::DepositAsset(asset.clone()),
            &DepositAssetRecord { pegged, decimals },
        );
        emit_event(&env, 1, (Symbol::new(&env, "dep_asset_add"), asset), pegged);
        Ok(())
    }

    /// Admin removes an asset from the accepted deposit list.
    pub fn remove_deposit_asset(env: Env, asset: Address) -> Result<(), EscrowError> {
        let config = Self::get_config(&env)?;
        config.admin.require_auth();

        env.storage()
            .persistent()
            .remove(&AssetDepositKey::DepositAsset(asset.clone()));
        emit_event(&env, 1, (Symbol::new(&env, "dep_asset_rm"), asset), ());
        Ok(())
    }

    /// The listing for a deposit asset, or `None` if not listed.
    pub fn get_deposit_asset(env: Env, asset: Address) -> Option<DepositAssetRecord> {
        env.storage()
            .persistent()
            .get(&AssetDepositKey::DepositAsset(asset))
    }

    /// Deposit in `asset`. `asset_amount` is in the asset's own units; it is
    /// converted to the escrow's base unit (rounding down) and that amount is
    /// credited to the goal. Only the credited equivalent is pulled from the
    /// borrower, so rounding dust is never taken.
    ///
    /// The base token needs no listing. An unlisted, removed or non-pegged
    /// asset, and an amount that converts to zero, are rejected before any
    /// token moves (`Unauthorized` / `InvalidAmount`).
    pub fn deposit_with_asset(
        env: Env,
        borrower: Address,
        goal_id: Symbol,
        asset: Address,
        asset_amount: i128,
    ) -> Result<(), EscrowError> {
        let config = Self::get_config(&env)?;
        if asset == config.token {
            return Self::do_deposit(env, borrower, goal_id, asset_amount, None);
        }

        Self::validate_positive_amount(asset_amount)?;
        let record: DepositAssetRecord = env
            .storage()
            .persistent()
            .get(&AssetDepositKey::DepositAsset(asset.clone()))
            .filter(|r: &DepositAssetRecord| r.pegged)
            .ok_or(EscrowError::Unauthorized)?;

        let base_dec = get_token_client(&env, &config.token).decimals();
        let credited = to_base_units(asset_amount, record.decimals, base_dec)?;
        Self::validate_positive_amount(credited)?;
        // Exactly what the credited amount is worth in the asset: no dust.
        let to_pull = from_base_units(credited, record.decimals, base_dec)?;

        Self::do_deposit(
            env.clone(),
            borrower.clone(),
            goal_id.clone(),
            credited,
            Some((asset.clone(), to_pull)),
        )?;
        emit_event(
            &env,
            1,
            (Symbol::new(&env, "deposit_asset"), borrower, goal_id),
            (asset, to_pull, credited),
        );
        Ok(())
    }
}
