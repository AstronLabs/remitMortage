// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

use soroban_sdk::{contracttype, Address, Bytes, BytesN, Symbol, Vec};

/// Configuration for the milestone disbursement contract.
#[contracttype]
#[derive(Clone, Debug, PartialEq)]
pub struct MilestoneConfig {
    /// Address authorized to release approved milestones.
    pub admin: Address,
    /// Token used by the linked lending pool (USDC).
    pub token: Address,
    /// Address of the lending pool that holds the loan capital.
    pub lending_pool: Address,
    /// Multisig governance signers allowed to approve milestones.
    pub approvers: Vec<Address>,
    /// Number of approver votes required to approve a milestone.
    pub threshold: u32,
    /// Minimum number of ledgers that must elapse between approval and release.
    pub min_delay_ledgers: u32,
    /// Basis points of a milestone's amount paid as a performance bonus from
    /// the bonus pool when it qualifies (approved on first submission and
    /// on or before its deadline). Zero disables bonuses entirely.
    pub performance_bonus_bps: u32,
}

/// Milestone status lifecycle.
#[contracttype]
#[derive(Clone, Debug, PartialEq)]
#[repr(u32)]
pub enum MilestoneStatus {
    Proposed = 0,
    Approved = 1,
    Disbursed = 2,
    Disputed = 3,
    Refunded = 4,
    /// A portion of the milestone amount has been released via
    /// `partially_approve_milestone`; the remainder is still pending and
    /// can be completed by further partial or full releases.
    PartiallyDisbursed = 5,
    /// Sent back by a governance approver for the contractor to resubmit.
    /// Once a milestone has ever been `Rejected`, it permanently forfeits
    /// eligibility for the first-submission performance bonus even after a
    /// successful resubmission and approval.
    Rejected = 6,
    /// Admin-waived: this milestone will never be disbursed, but does not
    /// block `complete_project` the way an unresolved `Proposed` or
    /// `Approved` milestone would. Terminal, like `Disbursed`/`Refunded`.
    Waived = 7,
}

/// What happens to a milestone's funds if its deadline passes with no
/// completion or rejection recorded. Chosen explicitly for every milestone
/// when it is proposed; there is no implicit default.
#[contracttype]
#[derive(Clone, Debug, PartialEq)]
pub enum DefaultResolution {
    /// Release the milestone's remaining amount to this recipient.
    Release(Address),
    /// Refund: the milestone is closed and its allocation stays with the
    /// lending pool.
    Refund,
}

/// Milestone record stored on-chain.
#[contracttype]
#[derive(Clone, Debug, PartialEq)]
pub struct MilestoneRecord {
    /// Loan / project this milestone draws funds from.
    pub loan_id: BytesN<32>,
    /// Contractor who receives the disbursement.
    pub contractor: Address,
    /// Optional validated recipient split. Shares use basis points and total 10,000.
    pub recipients: Option<Vec<RecipientShare>>,
    /// Amount to release for this milestone.
    pub amount: i128,
    /// IPFS evidence hash (content digest) proving milestone completion.
    pub evidence_hash: BytesN<32>,
    /// IPFS CID string (v0: 46 chars starting "Qm", v1: 59 chars starting "bafy").
    pub cid: Bytes,
    /// Current status in the lifecycle.
    pub status: MilestoneStatus,
    /// Number of governance votes the proposal has received.
    pub votes: u32,
    /// Ledger sequence at which the milestone was proposed.
    pub created_ledger: u32,
    /// Ledger sequence at which the milestone was approved and the timelock began.
    pub approved_ledger: u32,
    /// Ledger sequence at which the milestone was disputed (0 if not disputed).
    pub disputed_ledger: u32,
    /// Amount already released via partial approvals (0 until the first
    /// partial or full release). `amount - released_amount` is the
    /// remaining unreleased portion still pending.
    pub released_amount: i128,
    /// Ledger sequence by which approval must happen to remain eligible for
    /// the performance bonus. Defaults to a far-future ledger at proposal
    /// time (see `DEFAULT_MILESTONE_DEADLINE_LEDGERS`) and may be tightened
    /// by the contractor via `set_milestone_deadline`.
    pub deadline_ledger: u32,
    /// True once this milestone has ever been rejected and resubmitted —
    /// permanently disqualifies it from the performance bonus, even after a
    /// later resubmission is cleanly approved.
    pub was_resubmitted: bool,
    /// True once a performance bonus has been paid out for this milestone.
    pub bonus_awarded: bool,
    /// Applied by `apply_default_resolution` once `deadline_ledger` passes
    /// while the milestone is still `Proposed`. Never applies to a milestone
    /// that was approved, rejected or otherwise acted on before then.
    pub default_resolution: DefaultResolution,
}

#[contracttype]
#[derive(Clone, Debug, PartialEq)]
pub struct RecipientShare {
    pub recipient: Address,
    pub share_bps: u32,
}

/// A proposal to change the budget for an existing (pending) milestone.
/// Keyed by `Symbol` (human-readable milestone id) in storage.
#[contracttype]
#[derive(Clone, Debug, PartialEq)]
pub struct BudgetChangeProposal {
    /// Links to the actual `MilestoneRecord` (keyed by BytesN<32>).
    pub proposal_id: BytesN<32>,
    /// The new requested budget amount.
    pub new_amount: i128,
    /// Number of governance votes received so far.
    pub votes: u32,
    /// Whether the change has been applied to the milestone record.
    pub executed: bool,
}

/// Arbitration settings for milestone disputes, set by the admin per deployment.
#[contracttype]
#[derive(Clone, Debug, PartialEq)]
pub struct ArbitrationConfig {
    /// Addresses allowed to rule on a dispute.
    pub arbitrators: Vec<Address>,
    /// Matching votes (uphold or reject) needed to decide a dispute.
    pub threshold: u32,
    /// Ledgers the arbitrators have to decide once a dispute is raised.
    pub window_ledgers: u32,
}

/// How a milestone dispute ended.
#[contracttype]
#[derive(Clone, Debug, PartialEq)]
#[repr(u32)]
pub enum DisputeOutcome {
    /// Waiting for an arbitrator decision.
    Pending = 0,
    /// Arbitrators found the milestone was not met; it is refunded.
    Upheld = 1,
    /// Arbitrators found the milestone was met; the release schedule resumes.
    Rejected = 2,
    /// The window elapsed without a decision; the default resolution applied.
    TimedOut = 3,
}

/// An arbitration dispute over whether a milestone was met.
#[contracttype]
#[derive(Clone, Debug, PartialEq)]
pub struct DisputeRecord {
    /// Borrower or admin who raised the dispute.
    pub raised_by: Address,
    /// Milestone status before the dispute, restored if the dispute is rejected or times out.
    pub prior_status: MilestoneStatus,
    /// Ledger at which the dispute was raised.
    pub raised_ledger: u32,
    /// Last ledger on which arbitrators can still decide. Fixed at raise time.
    pub deadline_ledger: u32,
    /// Arbitrator votes to uphold the dispute so far.
    pub uphold_votes: u32,
    /// Arbitrator votes to reject the dispute so far.
    pub reject_votes: u32,
    pub outcome: DisputeOutcome,
}

/// Storage keys for the milestone contract.
#[contracttype]
#[derive(Clone)]
pub enum DataKey {
    /// Contract configuration.
    Config,
    /// Milestone keyed by proposal ID (BytesN<32>).
    Milestone(BytesN<32>),
    /// Tracks whether an approver has already voted on a proposal.
    Voted(BytesN<32>, Address),
    /// Total number of milestones proposed.
    MilestoneCount,
    /// Reentrancy guard flag — true while a mutating function is executing.
    Reentrant,
    /// Budget change proposal keyed by milestone Symbol.
    BudgetChange(Symbol),
    /// Tracks whether an approver has voted on a budget change.
    BudgetChangeVoted(Symbol, Address),
    /// Arbitration settings for milestone disputes.
    ArbitrationConfig,
    /// Arbitration dispute keyed by milestone proposal ID.
    Dispute(BytesN<32>),
    /// Tracks whether an arbitrator has voted on a dispute.
    DisputeVoted(BytesN<32>, Address),
    /// Accumulated token balance available to fund performance bonuses,
    /// held by this contract separately from any loan capital.
    BonusPool,
    /// Admin-set order of a loan's milestones, keyed by loan ID.
    MilestoneOrder(BytesN<32>),
}
