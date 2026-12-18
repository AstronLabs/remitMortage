// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

use soroban_sdk::contracterror;

#[contracterror]
#[derive(Copy, Clone, Debug, Eq, PartialEq, PartialOrd, Ord)]
#[repr(u32)]
pub enum MilestoneError {
    /// Contract has already been initialized.
    AlreadyInitialized = 1,
    /// Contract has not been initialized yet.
    NotInitialized = 2,
    /// Caller is not authorized to perform the action.
    Unauthorized = 3,
    /// Amount must be greater than zero.
    InvalidAmount = 4,
    /// Milestone not found.
    MilestoneNotFound = 5,
    /// Invalid milestone status for the requested action.
    InvalidStatus = 6,
    /// Evidence hash is required for milestone proposal.
    EvidenceRequired = 7,
    /// A milestone with this proposal ID already exists.
    MilestoneExists = 8,
    /// This approver has already voted on the proposal.
    AlreadyVoted = 9,
    /// Approver set must be non-empty and threshold within 1..=approvers.
    InvalidThreshold = 10,
    /// Provided IPFS CID does not match v0 (46-char "Qm…") or v1 (59-char "bafy…") format.
    InvalidCidFormat = 11,
    /// The minimum timelock between approval and release has not elapsed yet.
    TimelockNotElapsed = 12,
    /// Milestone is already disputed and cannot be disputed again.
    AlreadyDisputed = 13,
    /// Milestone cannot be disputed in its current status (only Approved/Disbursed).
    CannotDispute = 14,
    /// Refund operation failed (cross-contract call to lending pool).
    RefundFailed = 15,
    /// Contractor cannot also be the borrower for the same loan.
    SelfDealingNotAllowed = 16,
    /// Reentrancy guard is already set.
    ReentrancyGuard = 17,
    /// Budget change proposal not found.
    BudgetChangeNotFound = 18,
    /// Budget change proposal has already been executed.
    BudgetChangeAlreadyExecuted = 19,
    /// New budget exceeds the available loan allotment.
    BudgetChangeExceedsAllotment = 20,
    /// Arbitrators and window have not been configured by the admin.
    ArbitrationNotConfigured = 21,
    /// Arbitration window must be greater than zero ledgers.
    InvalidArbitrationWindow = 22,
    /// No arbitration dispute exists for this milestone.
    DisputeNotFound = 23,
    /// The dispute has already been resolved.
    DisputeAlreadyResolved = 24,
    /// The arbitration window has elapsed; only the timeout resolution applies.
    ArbitrationWindowElapsed = 25,
    /// The arbitration window is still open.
    ArbitrationWindowOpen = 26,
    /// Partial release amount must be greater than zero.
    InvalidPartialAmount = 27,
    /// Partial release amount exceeds the milestone's remaining unreleased amount.
    ExceedsRemainingAmount = 28,
    /// Milestone cannot be rejected in its current status (only Proposed).
    CannotReject = 29,
    /// Milestone cannot be resubmitted in its current status (only Rejected).
    CannotResubmit = 30,
    /// Performance bonus basis points must be within 0..=10000.
    InvalidBonusConfig = 31,
    /// A milestone deadline must be a future ledger sequence.
    InvalidDeadline = 32,
    /// A milestone order must list the same milestones of one loan, once each.
    InvalidMilestoneOrder = 33,
    /// A milestone that has been reached cannot be moved in the order.
    MilestoneOrderLocked = 34,
    /// The milestone's deadline has not passed yet, so its default cannot apply.
    DeadlineNotPassed = 35,
}
