// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

use soroban_sdk::contracterror;

/// Bridge adapter errors.
#[contracterror]
#[derive(Copy, Clone, Debug, Eq, PartialEq, PartialOrd, Ord)]
#[repr(u32)]
pub enum BridgeError {
    /// Bridge is paused and operations are not allowed.
    BridgePaused = 1,

    /// Amount is outside the allowed range (min/max).
    InvalidAmount = 2,

    /// Destination chain is not supported.
    UnsupportedChain = 3,

    /// Operation not found.
    OperationNotFound = 4,

    /// Operation has already been processed.
    AlreadyProcessed = 5,

    /// Amount mismatch between operations.
    AmountMismatch = 6,

    /// Chain identifier mismatch.
    ChainMismatch = 7,

    /// Invalid recipient address.
    InvalidRecipient = 8,

    /// Insufficient balance for operation.
    InsufficientBalance = 9,

    /// Signature verification failed.
    InvalidSignature = 10,

    /// Bridge is not initialized.
    NotInitialized = 11,

    /// Unauthorized access (not admin).
    Unauthorized = 12,

    /// Operation timeout.
    OperationTimeout = 13,

    /// Invalid asset identifier.
    InvalidAsset = 14,

    /// Malformed or truncated inbound bridge message payload.
    MalformedPayload = 15,

    /// Unsupported cross-chain message version.
    UnsupportedVersion = 16,

    /// The mint would push this source chain's rolling daily volume over
    /// its configured cap (issue #858).
    DailyVolumeCapExceeded = 17,

    /// `set_daily_cap` was asked to raise an existing positive cap — raises
    /// must go through propose_daily_cap_increase / execute_daily_cap_increase
    /// instead, since only raises are timelocked.
    CapIncreaseRequiresTimelock = 18,

    /// No pending cap increase exists for this source chain.
    NoPendingCapIncrease = 19,

    /// A pending cap increase exists but its timelock has not yet elapsed.
    CapChangeTimelockActive = 20,

    /// `initialize` was called on an already-initialized bridge.
    AlreadyInitialized = 21,
}
