#![no_std]

//! # deprader_router
//!
//! On-chain bounty router for DepRadar. A creator locks funds against a
//! security finding, researchers submit claims with a reference to their
//! proof, and the admin either releases the bounty to one specific claim or
//! rejects bad claims. If nobody is paid, the creator can reclaim the funds
//! once the bounty's deadline (plus a review window) has passed.
//!
//! ```text
//! create_bounty ──► Open ──submit_claim──► claim: Pending
//!                    │                        ├─ reject_claim → Rejected (bounty stays Open)
//!                    │                        └─ release      → Accepted, bounty Released
//!                    └─ cancel_bounty ──► Cancelled (funds back to creator)
//! ```

use soroban_sdk::{
    contract, contracterror, contractimpl, contracttype, symbol_short, token, Address, Env,
    IntoVal, String, TryFromVal, Val,
};

/// Ledgers per day at Stellar's ~5s close time.
const DAY_IN_LEDGERS: u32 = 17_280;
const INSTANCE_TTL_THRESHOLD: u32 = 29 * DAY_IN_LEDGERS;
const INSTANCE_TTL_EXTEND_TO: u32 = 30 * DAY_IN_LEDGERS;
const PERSISTENT_TTL_THRESHOLD: u32 = 60 * DAY_IN_LEDGERS;
const PERSISTENT_TTL_EXTEND_TO: u32 = 90 * DAY_IN_LEDGERS;

/// Seconds after the deadline during which the admin can still review
/// pending claims before the creator may reclaim the funds.
pub const REVIEW_WINDOW_SECS: u64 = 7 * 24 * 60 * 60;
/// Longest a bounty may stay open for claims.
pub const MAX_BOUNTY_DURATION_SECS: u64 = 365 * 24 * 60 * 60;
/// Default upper bound on claims per bounty, so one bounty can't be spammed
/// into unbounded storage. The admin may override it via
/// [`DepRaderRouter::set_max_claims_per_bounty`] within
/// [`MIN_CLAIMS_PER_BOUNTY`]..=[`MAX_CLAIMS_PER_BOUNTY_LIMIT`].
pub const MAX_CLAIMS_PER_BOUNTY: u32 = 50;
/// Lower bound accepted by [`DepRaderRouter::set_max_claims_per_bounty`].
pub const MIN_CLAIMS_PER_BOUNTY: u32 = 1;
/// Upper bound accepted by [`DepRaderRouter::set_max_claims_per_bounty`].
pub const MAX_CLAIMS_PER_BOUNTY_LIMIT: u32 = 200;
/// Upper bound on the number of claims indexed per claimant. The per-claimant
/// index is a single persistent vector, so this cap keeps it bounded in size;
/// once a claimant reaches it, further `submit_claim` calls fail with
/// [`Error::TooManyClaims`].
pub const MAX_CLAIMS_PER_CLAIMANT: u32 = 200;
/// Upper bound on the number of bounties indexed per creator. The per-creator
/// index is a single persistent vector, so this cap keeps it bounded in size;
/// once a creator reaches it, further `create_bounty` calls fail with
/// [`Error::TooManyBounties`].
pub const MAX_BOUNTIES_PER_CREATOR: u32 = 200;
/// Upper bound on the number of distinct funders per bounty. The funder list
/// is a single persistent vector, so this cap keeps it bounded in size; once a
/// bounty reaches it, further `fund_bounty` calls from new funders fail with
/// [`Error::TooManyFunders`].
pub const MAX_FUNDERS_PER_BOUNTY: u32 = 100;
/// Upper bound (in bytes) for `issue_ref` / `proof_ref`.
pub const MAX_REF_LEN: u32 = 256;
/// Upper bound (in bytes) for the optional `package` metadata field.
pub const MAX_PACKAGE_LEN: u32 = 128;
/// Upper bound (in bytes) for the optional `ecosystem` metadata field.
pub const MAX_ECOSYSTEM_LEN: u32 = 32;
/// Maximum share of a released bounty that may be routed to the project's
/// Drips list, in basis points (20%).
pub const MAX_DRIPS_SHARE_BPS: u32 = 2_000;
/// Basis points denominator (100%).
pub const BPS_DENOMINATOR: u32 = 10_000;
/// Seconds after a rejection during which the claimant may appeal it.
pub const APPEAL_WINDOW_SECS: u64 = 7 * 24 * 60 * 60;
/// Upper bound accepted by [`DepRaderRouter::set_review_window`]. A larger
/// window would keep a creator from reclaiming funds for an unreasonable
/// amount of time while a claim is pending.
pub const MAX_REVIEW_WINDOW_SECS: u64 = 30 * 24 * 60 * 60;

/// Contract-wide limits exposed to front ends via [`DepRaderRouter::get_config`].
#[contracttype]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Config {
    pub review_window_secs: u64,
    pub max_claims_per_bounty: u32,
    pub max_ref_len: u32,
    pub max_bounty_duration_secs: u64,
}

#[contracttype]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BountyStatus {
    Open,
    Released,
    Cancelled,
}

#[contracttype]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ClaimStatus {
    Pending,
    Rejected,
    Accepted,
    Withdrawn,
    Appealed,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Bounty {
    pub creator: Address,
    pub issue_ref: String,
    /// Optional ecosystem the finding belongs to (e.g. `soroban`).
    pub ecosystem: Option<String>,
    /// Optional package name the finding affects.
    pub package: Option<String>,
    /// Optional severity score for the finding.
    pub severity: Option<u32>,
    pub amount: i128,
    pub token: Address,
    pub status: BountyStatus,
    /// Ledger timestamp the bounty was created at.
    pub created_at: u64,
    /// Ledger timestamp after which no new claims are accepted.
    pub deadline: u64,
    /// Total claims ever submitted; claim IDs are `0..claim_count`.
    pub claim_count: u32,
    /// Claims still awaiting an admin decision.
    pub pending_claims: u32,
    /// Track contributions per funder for proportional refunds.
    pub funders: soroban_sdk::Vec<(Address, i128)>,
    /// Optional share of the payout (in basis points) routed to the project's
    /// Drips list on release. Capped at [`MAX_DRIPS_SHARE_BPS`].
    pub drips_share_bps: u32,
    /// Optional destination address for the Drips share. Required when
    /// `drips_share_bps` is non-zero.
    pub drips_destination: Option<Address>,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Claim {
    pub claimant: Address,
    pub proof_ref: String,
    pub submitted_at: u64,
    pub status: ClaimStatus,
    /// Optional SHA-256 digest of the evidence backing this claim.
    pub evidence_hash: Option<soroban_sdk::BytesN<32>>,
    /// Ledger timestamp the claim was rejected at, if it was rejected.
    pub rejected_at: Option<u64>,
}

#[contracttype]
enum DataKey {
    Admin,
    PendingAdmin,
    NextBountyId,
    Bounty(u64),
    BountyProof(u64),
    Claim(u64, u32),
    ClaimBy(u64, Address),
    /// Per-claimant index of `(bounty_id, claim_id)` pairs, in submission
    /// order, capped at [`MAX_CLAIMS_PER_CLAIMANT`].
    ClaimsOf(Address),
    /// Per-creator index of bounty IDs, in creation order, capped at
    /// [`MAX_BOUNTIES_PER_CREATOR`].
    BountiesOf(Address),
    AllowedToken(Address),
    MinAmount(Address),
    Paused,
    /// Addresses allowed to review claims alongside the admin.
    Reviewer(Address),
    /// Admin-configured address that receives Drips streamed funds.
    PoolAddress,
    /// Pool balance per token, tracked so bounties can be opened from it.
    PoolBalance(Address),
    /// Number of payouts released to a claimant.
    Reputation(Address),
    /// Total amount paid out to a claimant, per token.
    TotalPayout(Address, Address),
    /// Admin-configured review window, in seconds after a bounty's deadline.
    ReviewWindowSecs,
    /// Admin-configured cap on claims per bounty.
    MaxClaimsPerBounty,
    /// Number of distinct reviewer approvals required before a claim is
    /// released. Defaults to 1 when unset.
    ApprovalsRequired,
    /// Distinct reviewers that have approved a given claim.
    Approvals(u64, u32),
    /// Admin-configured platform fee: `(fee_bps, treasury)`.
    PlatformFee,
}

#[contracterror]
#[derive(Copy, Clone, Debug, Eq, PartialEq, PartialOrd, Ord)]
pub enum Error {
    InvalidAmount = 1,
    BountyNotFound = 3,
    AlreadyInitialized = 5,
    NotInitialized = 6,
    NotAuthorized = 7,
    InvalidDeadline = 10,
    InvalidReference = 11,
    BountyNotOpen = 12,
    ClaimWindowClosed = 13,
    DuplicateClaim = 14,
    TooManyClaims = 15,
    ClaimNotFound = 16,
    ClaimNotPending = 17,
    CancelTooEarly = 18,
    NoPendingAdmin = 19,
    InvalidShares = 20,
    TokenNotAllowed = 21,
    Paused = 22,
    CreatorCannotClaim = 23,
    AmountTooSmall = 24,
    InvalidDripsShare = 25,
    PoolNotConfigured = 26,
    InsufficientPoolBalance = 27,
    TooManyBounties = 28,
    InvalidMaxClaims = 29,
    ClaimNotRejected = 30,
    AppealWindowClosed = 31,
    InvalidApprovalsRequired = 32,
    AlreadyApproved = 33,
    InvalidPlatformFee = 34,
    TooManyFunders = 35,
    ReviewerIsClaimant = 36,
    InvalidReviewWindow = 37,
}

#[contract]
pub struct DepRaderRouter;

#[contractimpl]
impl DepRaderRouter {
    // ---------------------------------------------------------------- admin

    /// Pauses or resumes operations that can lock or distribute bounty funds.
    pub fn set_paused(env: Env, paused: bool) -> Result<(), Error> {
        let admin = require_admin(&env)?;
        env.storage().instance().set(&DataKey::Paused, &paused);
        bump_instance(&env);
        env.events()
            .publish((symbol_short!("pause"),), (paused, admin));
        Ok(())
    }

    /// Returns the router contract crate version.
    pub fn version(env: Env) -> String {
        String::from_str(&env, env!("CARGO_PKG_VERSION"))
    }

    /// Returns whether bounty operations are paused. New deployments start
    /// unpaused.
    pub fn is_paused(env: Env) -> bool {
        env.storage()
            .instance()
            .get(&DataKey::Paused)
            .unwrap_or(false)
    }

    /// Sets the contract admin. Must be called once before any bounty can be
    /// created, so funds are never locked in a contract nobody can resolve.
    pub fn initialize(env: Env, admin: Address) -> Result<(), Error> {
        if env.storage().instance().has(&DataKey::Admin) {
            return Err(Error::AlreadyInitialized);
        }

        admin.require_auth();
        env.storage().instance().set(&DataKey::Admin, &admin);
        bump_instance(&env);

        env.events().publish((symbol_short!("admin_set"),), admin);
        Ok(())
    }

    /// First step of an admin rotation: the current admin nominates a
    /// successor. Nothing changes until the successor accepts.
    pub fn propose_admin(env: Env, new_admin: Address) -> Result<(), Error> {
        let admin = require_admin(&env)?;
        env.storage()
            .instance()
            .set(&DataKey::PendingAdmin, &new_admin);

        env.events()
            .publish((symbol_short!("admin_prp"), admin), new_admin);
        Ok(())
    }

    /// Second step of an admin rotation: the nominee accepts and becomes the
    /// admin. Requiring the nominee's signature means a mistyped address
    /// can't lock everyone out of the contract.
    pub fn accept_admin(env: Env) -> Result<(), Error> {
        let pending: Address = env
            .storage()
            .instance()
            .get(&DataKey::PendingAdmin)
            .ok_or(Error::NoPendingAdmin)?;
        pending.require_auth();

        let previous: Option<Address> = env.storage().instance().get(&DataKey::Admin);
        env.storage().instance().set(&DataKey::Admin, &pending);
        env.storage().instance().remove(&DataKey::PendingAdmin);
        bump_instance(&env);

        env.events().publish(
            (symbol_short!("admin_set"),),
            (previous, pending.clone()),
        );
        env.events()
            .publish((symbol_short!("admin_rot"),), (previous, pending));
        Ok(())
    }

    pub fn get_admin(env: Env) -> Option<Address> {
        env.storage().instance().get(&DataKey::Admin)
    }

    pub fn get_pending_admin(env: Env) -> Option<Address> {
        env.storage().instance().get(&DataKey::PendingAdmin)
    }

    /// Admin-only: grants `reviewer` the right to reject and release claims.
    pub fn add_reviewer(env: Env, reviewer: Address) -> Result<(), Error> {
        let admin = require_admin(&env)?;
        set_persistent(&env, &DataKey::Reviewer(reviewer.clone()), &true);
        env.events()
            .publish((symbol_short!("rev_add"),), (reviewer, admin));
        Ok(())
    }

    /// Admin-only: revokes a reviewer's rights.
    pub fn remove_reviewer(env: Env, reviewer: Address) -> Result<(), Error> {
        let admin = require_admin(&env)?;
        env.storage()
            .persistent()
            .remove(&DataKey::Reviewer(reviewer.clone()));
        env.events()
            .publish((symbol_short!("rev_rem"),), (reviewer, admin));
        Ok(())
    }

    /// Returns whether `reviewer` is currently allowed to review claims.
    pub fn is_reviewer(env: Env, reviewer: Address) -> bool {
        env.storage()
            .persistent()
            .get(&DataKey::Reviewer(reviewer))
            .unwrap_or(false)
    }

    /// Admin-only: sets the review window (seconds after a bounty's deadline
    /// during which pending claims can still be reviewed). Defaults to
    /// [`REVIEW_WINDOW_SECS`].
    pub fn set_review_window(env: Env, secs: u64) -> Result<(), Error> {
        let admin = require_admin(&env)?;
        if secs > MAX_REVIEW_WINDOW_SECS {
            return Err(Error::InvalidReviewWindow);
        }
        env.storage()
            .instance()
            .set(&DataKey::ReviewWindowSecs, &secs);
        bump_instance(&env);
        env.events()
            .publish((symbol_short!("rev_win"),), (secs, admin));
        Ok(())
    }

    /// Returns the configured review window, defaulting to
    /// [`REVIEW_WINDOW_SECS`].
    pub fn get_review_window(env: Env) -> u64 {
        review_window_secs(&env)
    }

    /// Admin-only: sets the maximum number of claims allowed per bounty.
    /// Must be within [`MIN_CLAIMS_PER_BOUNTY`]..=[`MAX_CLAIMS_PER_BOUNTY_LIMIT`].
    /// Defaults to [`MAX_CLAIMS_PER_BOUNTY`].
    pub fn set_max_claims_per_bounty(env: Env, max_claims: u32) -> Result<(), Error> {
        let admin = require_admin(&env)?;
        if !(MIN_CLAIMS_PER_BOUNTY..=MAX_CLAIMS_PER_BOUNTY_LIMIT).contains(&max_claims) {
            return Err(Error::InvalidMaxClaims);
        }
        env.storage()
            .instance()
            .set(&DataKey::MaxClaimsPerBounty, &max_claims);
        bump_instance(&env);
        env.events()
            .publish((symbol_short!("max_clm"),), (max_claims, admin));
        Ok(())
    }

    /// Returns the configured maximum number of claims per bounty, defaulting
    /// to [`MAX_CLAIMS_PER_BOUNTY`].
    pub fn get_max_claims_per_bounty(env: Env) -> u32 {
        max_claims_per_bounty(&env)
    }

    /// Admin-only: sets how many distinct reviewer approvals are required
    /// before a claim can be released. Must be at least 1.
    pub fn set_approvals_required(env: Env, required: u32) -> Result<(), Error> {
        let admin = require_admin(&env)?;
        if required == 0 {
            return Err(Error::InvalidApprovalsRequired);
        }
        env.storage()
            .instance()
            .set(&DataKey::ApprovalsRequired, &required);
        bump_instance(&env);
        env.events()
            .publish((symbol_short!("appr_req"),), (required, admin));
        Ok(())
    }

    /// Returns how many distinct reviewer approvals a release requires.
    /// Defaults to 1.
    pub fn get_approvals_required(env: Env) -> u32 {
        env.storage()
            .instance()
            .get(&DataKey::ApprovalsRequired)
            .unwrap_or(1)
    }

    /// Returns the contract's limits so front ends don't hard-code them.
    pub fn get_config(env: Env) -> Config {
        Config {
            review_window_secs: review_window_secs(&env),
            max_claims_per_bounty: max_claims_per_bounty(&env),
            max_ref_len: MAX_REF_LEN,
            max_bounty_duration_secs: MAX_BOUNTY_DURATION_SECS,
        }
    }

    // --------------------------------------------------- token allowlist

    /// Admin-only: adds a token to the allowlist.
    pub fn allow_token(env: Env, token: Address) -> Result<(), Error> {
        let admin = require_admin(&env)?;
        set_persistent(&env, &DataKey::AllowedToken(token.clone()), &true);
        env.events()
            .publish((symbol_short!("tkn_allow"),), (token, admin));
        Ok(())
    }

    /// Admin-only: removes a token from the allowlist.
    pub fn disallow_token(env: Env, token: Address) -> Result<(), Error> {
        let admin = require_admin(&env)?;
        env.storage()
            .persistent()
            .remove(&DataKey::AllowedToken(token.clone()));
        env.events()
            .publish((symbol_short!("tkn_deny"),), (token, admin));
        Ok(())
    }

    /// Checks if a token is on the allowlist.
    pub fn is_token_allowed(env: Env, token: Address) -> bool {
        env.storage()
            .persistent()
            .get(&DataKey::AllowedToken(token))
            .unwrap_or(false)
    }

    /// Admin-only: sets the minimum bounty amount for a token. Bounties in
    /// that token below this amount are rejected with `AmountTooSmall`.
    pub fn set_min_amount(env: Env, token: Address, min_amount: i128) -> Result<(), Error> {
        let admin = require_admin(&env)?;
        if min_amount < 0 {
            return Err(Error::InvalidAmount);
        }
        set_persistent(&env, &DataKey::MinAmount(token.clone()), &min_amount);
        env.events()
            .publish((symbol_short!("min_set"),), (token, min_amount, admin));
        Ok(())
    }

    /// Returns the minimum bounty amount for a token (0 if unset).
    pub fn get_min_amount(env: Env, token: Address) -> i128 {
        env.storage()
            .persistent()
            .get(&DataKey::MinAmount(token))
            .unwrap_or(0)
    }

    // ----------------------------------------------------------- drips pool

    /// Admin-only: sets the pool address that receives Drips streamed funds.
    /// Funds streamed to this address are credited to the pool balance when
    /// deposited via [`DepRaderRouter::deposit_to_pool`].
    pub fn set_pool_address(env: Env, pool: Address) -> Result<(), Error> {
        let admin = require_admin(&env)?;
        set_persistent(&env, &DataKey::PoolAddress, &pool);
        env.events()
            .publish((symbol_short!("pool_set"),), (pool, admin));
        Ok(())
    }

    /// Returns the configured Drips pool address, if any.
    pub fn get_pool_address(env: Env) -> Option<Address> {
        env.storage().persistent().get(&DataKey::PoolAddress)
    }

    /// Returns the tracked pool balance for `token`.
    pub fn get_pool_balance(env: Env, token: Address) -> i128 {
        env.storage()
            .persistent()
            .get(&DataKey::PoolBalance(token))
            .unwrap_or(0)
    }

    /// Credits `amount` of `token` to the pool balance. The pool address (or
    /// the admin) must authorize the deposit, and the tokens are transferred
    /// from `from` into the contract. This is how Drips streamed funds enter
    /// the pool.
    pub fn deposit_to_pool(
        env: Env,
        from: Address,
        token: Address,
        amount: i128,
    ) -> Result<(), Error> {
        from.require_auth();

        if Self::is_paused(env.clone()) {
            return Err(Error::Paused);
        }

        if amount <= 0 {
            return Err(Error::InvalidAmount);
        }

        if !Self::is_token_allowed(env.clone(), token.clone()) {
            return Err(Error::TokenNotAllowed);
        }

        let pool: Address = env
            .storage()
            .persistent()
            .get(&DataKey::PoolAddress)
            .ok_or(Error::PoolNotConfigured)?;
        let admin = stored_admin(&env)?;
        if from != pool && from != admin {
            return Err(Error::NotAuthorized);
        }

        let balance_key = DataKey::PoolBalance(token.clone());
        let balance: i128 = env.storage().persistent().get(&balance_key).unwrap_or(0);
        set_persistent(&env, &balance_key, &(balance + amount));

        token::Client::new(&env, &token).transfer(&from, &env.current_contract_address(), &amount);

        env.events()
            .publish((symbol_short!("pool_dep"),), (from, token, amount));
        Ok(())
    }

    /// Admin-only: opens a bounty funded from the pool balance instead of
    /// from a creator's wallet. The pool balance for `token` is debited and
    /// the admin becomes the bounty's creator.
    #[allow(clippy::too_many_arguments)]
    pub fn create_bounty_from_pool(
        env: Env,
        issue_ref: String,
        ecosystem: Option<String>,
        package: Option<String>,
        severity: Option<u32>,
        amount: i128,
        token: Address,
        deadline: u64,
    ) -> Result<u64, Error> {
        let admin = require_admin(&env)?;

        if Self::is_paused(env.clone()) {
            return Err(Error::Paused);
        }

        if !Self::is_token_allowed(env.clone(), token.clone()) {
            return Err(Error::TokenNotAllowed);
        }
        if amount <= 0 {
            return Err(Error::InvalidAmount);
        }
        let min_amount: i128 = env
            .storage()
            .persistent()
            .get(&DataKey::MinAmount(token.clone()))
            .unwrap_or(0);
        if amount < min_amount {
            return Err(Error::AmountTooSmall);
        }
        check_ref(&issue_ref)?;
        check_metadata(&ecosystem, &package)?;
        let now = env.ledger().timestamp();
        if deadline <= now || deadline - now > MAX_BOUNTY_DURATION_SECS {
            return Err(Error::InvalidDeadline);
        }

        let balance_key = DataKey::PoolBalance(token.clone());
        let balance: i128 = env.storage().persistent().get(&balance_key).unwrap_or(0);
        if balance < amount {
            return Err(Error::InsufficientPoolBalance);
        }
        set_persistent(&env, &balance_key, &(balance - amount));

        let bounty_id: u64 = env
            .storage()
            .instance()
            .get(&DataKey::NextBountyId)
            .unwrap_or(1);
        env.storage()
            .instance()
            .set(&DataKey::NextBountyId, &(bounty_id + 1));
        bump_instance(&env);

        let mut funders = soroban_sdk::Vec::new(&env);
        funders.push_back((admin.clone(), amount));

        let bounty = Bounty {
            creator: admin.clone(),
            issue_ref,
            ecosystem,
            package,
            severity,
            amount,
            token: token.clone(),
            status: BountyStatus::Open,
            created_at: now,
            deadline,
            claim_count: 0,
            pending_claims: 0,
            funders,
            drips_share_bps: 0,
            drips_destination: None,
        };
        set_persistent(&env, &DataKey::Bounty(bounty_id), &bounty);

        // Index the bounty under its creator for profile lookups.
        let bounties_key = DataKey::BountiesOf(admin.clone());
        let mut bounties: soroban_sdk::Vec<u64> =
            get_persistent(&env, &bounties_key).unwrap_or_else(|| soroban_sdk::Vec::new(&env));
        if bounties.len() >= MAX_BOUNTIES_PER_CREATOR {
            return Err(Error::TooManyBounties);
        }
        bounties.push_back(bounty_id);
        set_persistent(&env, &bounties_key, &bounties);

        env.events().publish(
            (symbol_short!("pool_bty"), bounty_id),
            (admin, token, amount, deadline),
        );
        Ok(bounty_id)
    }

    // ------------------------------------------------------------- bounties

    /// Locks `amount` of `token` from `creator` against a new bounty and
    /// returns its contract-assigned ID. Claims are accepted until
    /// `deadline` (a ledger timestamp, in seconds).
    ///
    /// `ecosystem`, `package` and `severity` are optional structured finding
    /// metadata; when provided they are validated and stored alongside the
    /// free-text `issue_ref`.
    ///
    /// `drips_share_bps` optionally routes a share of the payout to the
    /// project's Drips list at `drips_destination` on release. The share is
    /// capped at [`MAX_DRIPS_SHARE_BPS`]; a non-zero share requires a
    /// destination, and a zero share must not carry one.
    #[allow(clippy::too_many_arguments)]
    pub fn create_bounty(
        env: Env,
        creator: Address,
        issue_ref: String,
        ecosystem: Option<String>,
        package: Option<String>,
        severity: Option<u32>,
        amount: i128,
        token: Address,
        deadline: u64,
        drips_share_bps: u32,
        drips_destination: Option<Address>,
    ) -> Result<u64, Error> {
        creator.require_auth();

        if Self::is_paused(env.clone()) {
            return Err(Error::Paused);
        }

        stored_admin(&env)?;
        if !Self::is_token_allowed(env.clone(), token.clone()) {
            return Err(Error::TokenNotAllowed);
        }
        if amount <= 0 {
            return Err(Error::InvalidAmount);
        }
        let min_amount: i128 = env
            .storage()
            .persistent()
            .get(&DataKey::MinAmount(token.clone()))
            .unwrap_or(0);
        if amount < min_amount {
            return Err(Error::AmountTooSmall);
        }
        check_ref(&issue_ref)?;
        check_metadata(&ecosystem, &package)?;
        check_drips_share(drips_share_bps, &drips_destination)?;
        let now = env.ledger().timestamp();
        if deadline <= now || deadline - now > MAX_BOUNTY_DURATION_SECS {
            return Err(Error::InvalidDeadline);
        }

        let bounty_id: u64 = env
            .storage()
            .instance()
            .get(&DataKey::NextBountyId)
            .unwrap_or(1);
        env.storage()
            .instance()
            .set(&DataKey::NextBountyId, &(bounty_id + 1));
        bump_instance(&env);

        let mut funders = soroban_sdk::Vec::new(&env);
        funders.push_back((creator.clone(), amount));

        let bounty = Bounty {
            creator: creator.clone(),
            issue_ref,
            ecosystem,
            package,
            severity,
            amount,
            token: token.clone(),
            status: BountyStatus::Open,
            created_at: now,
            deadline,
            claim_count: 0,
            pending_claims: 0,
            funders,
            drips_share_bps,
            drips_destination,
        };
        set_persistent(&env, &DataKey::Bounty(bounty_id), &bounty);

        // Index the bounty under its creator for profile lookups.
        let bounties_key = DataKey::BountiesOf(creator.clone());
        let mut bounties: soroban_sdk::Vec<u64> =
            get_persistent(&env, &bounties_key).unwrap_or_else(|| soroban_sdk::Vec::new(&env));
        if bounties.len() >= MAX_BOUNTIES_PER_CREATOR {
            return Err(Error::TooManyBounties);
        }
        bounties.push_back(bounty_id);
        set_persistent(&env, &bounties_key, &bounties);

        token::Client::new(&env, &token).transfer(
            &creator,
            &env.current_contract_address(),
            &amount,
        );

        env.events().publish(
            (symbol_short!("created"), bounty_id),
            (creator, token, amount, deadline),
        );
        Ok(bounty_id)
    }

    /// Opens a bounty and records the SHA-256 digest of its confirmed report.
    /// The digest is stored separately so existing bounty records remain readable.
    pub fn create_bounty_with_proof(
        env: Env,
        creator: Address,
        issue_ref: String,
        proof_ref: soroban_sdk::BytesN<32>,
        amount: i128,
        token: Address,
        deadline: u64,
    ) -> Result<u64, Error> {
        let id = Self::create_bounty(
            env.clone(),
            creator,
            issue_ref,
            None,
            None,
            None,
            amount,
            token,
            deadline,
            0,
            None,
        )?;
        set_persistent(&env, &DataKey::BountyProof(id), &proof_ref);
        Ok(id)
    }

    /// Returns the report digest for a bounty created with a proof.
    pub fn bounty_proof(env: Env, bounty_id: u64) -> Option<soroban_sdk::BytesN<32>> {
        env.storage()
            .persistent()
            .get(&DataKey::BountyProof(bounty_id))
    }

    /// Reads back the stored state for a bounty, if one exists.
    pub fn get_bounty(env: Env, bounty_id: u64) -> Option<Bounty> {
        env.storage().persistent().get(&DataKey::Bounty(bounty_id))
    }

    /// Number of bounties created so far. Bounty IDs are `1..=bounty_count`.
    pub fn bounty_count(env: Env) -> u64 {
        let next: u64 = env
            .storage()
            .instance()
            .get(&DataKey::NextBountyId)
            .unwrap_or(1);
        next - 1
    }

    /// Adds funds to an existing open bounty in the same token.
    pub fn fund_bounty(
        env: Env,
        funder: Address,
        bounty_id: u64,
        amount: i128,
    ) -> Result<(), Error> {
        funder.require_auth();

        if Self::is_paused(env.clone()) {
            return Err(Error::Paused);
        }

        if amount <= 0 {
            return Err(Error::InvalidAmount);
        }

        let key = DataKey::Bounty(bounty_id);
        let mut bounty: Bounty = get_persistent(&env, &key).ok_or(Error::BountyNotFound)?;
        if bounty.status != BountyStatus::Open {
            return Err(Error::BountyNotOpen);
        }
        if env.ledger().timestamp() >= bounty.deadline {
            return Err(Error::ClaimWindowClosed);
        }

        // Track this contribution for proportional refunds
        let mut found = false;
        for i in 0..bounty.funders.len() {
            let (addr, existing) = bounty.funders.get(i).unwrap();
            if addr == funder {
                bounty.funders.set(i, (addr, existing + amount));
                found = true;
                break;
            }
        }
        if !found {
            if bounty.funders.len() >= MAX_FUNDERS_PER_BOUNTY {
                return Err(Error::TooManyFunders);
            }
            bounty.funders.push_back((funder.clone(), amount));
        }

        bounty.amount += amount;
        set_persistent(&env, &key, &bounty);

        token::Client::new(&env, &bounty.token).transfer(
            &funder,
            &env.current_contract_address(),
            &amount,
        );

        env.events()
            .publish((symbol_short!("funded"), bounty_id), (funder, amount));
        Ok(())
    }

    /// Extends the deadline of an open bounty. Only the creator can extend,
    /// and only to a later time within MAX_BOUNTY_DURATION_SECS of created_at.
    pub fn extend_deadline(
        env: Env,
        creator: Address,
        bounty_id: u64,
        new_deadline: u64,
    ) -> Result<(), Error> {
        creator.require_auth();

        let key = DataKey::Bounty(bounty_id);
        let mut bounty: Bounty = get_persistent(&env, &key).ok_or(Error::BountyNotFound)?;
        if bounty.status != BountyStatus::Open {
            return Err(Error::BountyNotOpen);
        }
        if bounty.creator != creator {
            return Err(Error::NotAuthorized);
        }
        if new_deadline <= bounty.deadline {
            return Err(Error::InvalidDeadline);
        }
        if new_deadline - bounty.created_at > MAX_BOUNTY_DURATION_SECS {
            return Err(Error::InvalidDeadline);
        }

        bounty.deadline = new_deadline;
        set_persistent(&env, &key, &bounty);

        env.events().publish(
            (symbol_short!("extended"), bounty_id),
            (creator, new_deadline),
        );
        Ok(())
    }

    /// Refunds an open bounty to its creator.
    ///
    /// - The admin may cancel at any time (e.g. the finding was invalid).
    /// - The creator may cancel once the deadline has passed with no pending
    ///   claims, or once the review window after the deadline has also
    ///   passed. Funds can never be locked forever, but a creator also can't
    ///   pull them out from under a claimant who is still awaiting review.
    pub fn cancel_bounty(env: Env, caller: Address, bounty_id: u64) -> Result<(), Error> {
        caller.require_auth();

        let key = DataKey::Bounty(bounty_id);
        let mut bounty: Bounty = get_persistent(&env, &key).ok_or(Error::BountyNotFound)?;
        if bounty.status != BountyStatus::Open {
            return Err(Error::BountyNotOpen);
        }

        let is_admin = stored_admin(&env)? == caller;
        // Admin can cancel even when paused to return funds
        if !is_admin && Self::is_paused(env.clone()) {
            return Err(Error::Paused);
        }

        if !is_admin {
            if caller != bounty.creator {
                return Err(Error::NotAuthorized);
            }
            let now = env.ledger().timestamp();
            let deadline_passed = now >= bounty.deadline;
            let review_deadline = bounty
                .deadline
                .checked_add(review_window_secs(&env))
                .ok_or(Error::InvalidDeadline)?;
            let review_over = now >= review_deadline;
            if !(review_over || (deadline_passed && bounty.pending_claims == 0)) {
                return Err(Error::CancelTooEarly);
            }
        }

        // State first, transfer last.
        bounty.status = BountyStatus::Cancelled;
        set_persistent(&env, &key, &bounty);

        // Refund each funder proportionally
        let token_client = token::Client::new(&env, &bounty.token);
        for i in 0..bounty.funders.len() {
            let (funder, amount) = bounty.funders.get(i).unwrap();
            token_client.transfer(&env.current_contract_address(), &funder, &amount);
        }

        env.events().publish(
            (symbol_short!("cancelled"), bounty_id),
            (caller, bounty.amount),
        );
        Ok(())
    }

    /// Refunds an expired bounty to its funders, callable by anyone.
    ///
    /// Anyone may call this once the deadline plus the review window has
    /// passed and no claims are still pending, so funds can never be locked
    /// forever even if the creator disappears. Funders are refunded
    /// proportionally, exactly like [`Self::cancel_bounty`].
    pub fn expire_bounty(env: Env, bounty_id: u64) -> Result<(), Error> {
        let key = DataKey::Bounty(bounty_id);
        let mut bounty: Bounty = get_persistent(&env, &key).ok_or(Error::BountyNotFound)?;
        if bounty.status != BountyStatus::Open {
            return Err(Error::BountyNotOpen);
        }
        if Self::is_paused(env.clone()) {
            return Err(Error::Paused);
        }

        let now = env.ledger().timestamp();
        let review_deadline = bounty
            .deadline
            .checked_add(review_window_secs(&env))
            .ok_or(Error::InvalidDeadline)?;
        if now < review_deadline {
            return Err(Error::CancelTooEarly);
        }
        if bounty.pending_claims != 0 {
            return Err(Error::CancelTooEarly);
        }

        // State first, transfer last.
        bounty.status = BountyStatus::Cancelled;
        set_persistent(&env, &key, &bounty);

        // Refund each funder proportionally
        let token_client = token::Client::new(&env, &bounty.token);
        for i in 0..bounty.funders.len() {
            let (funder, amount) = bounty.funders.get(i).unwrap();
            token_client.transfer(&env.current_contract_address(), &funder, &amount);
        }

        env.events().publish(
            (symbol_short!("expired"), bounty_id),
            (bounty.amount,),
        );
        Ok(())
    }

    // --------------------------------------------------------------- claims

    /// Records a claim against an open bounty and returns its claim ID.
    /// Moves no funds. Any number of researchers may claim the same bounty
    /// (up to the configured claims-per-bounty cap, one claim per address), so a junk
    /// claim submitted first can't block a real one.
    pub fn submit_claim(
        env: Env,
        bounty_id: u64,
        claimant: Address,
        proof_ref: String,
        evidence_hash: Option<soroban_sdk::BytesN<32>>,
    ) -> Result<u32, Error> {
        claimant.require_auth();

        if Self::is_paused(env.clone()) {
            return Err(Error::Paused);
        }

        check_ref(&proof_ref)?;

        let key = DataKey::Bounty(bounty_id);
        let mut bounty: Bounty = get_persistent(&env, &key).ok_or(Error::BountyNotFound)?;
        if bounty.status != BountyStatus::Open {
            return Err(Error::BountyNotOpen);
        }
        if claimant == bounty.creator {
            return Err(Error::CreatorCannotClaim);
        }
        let now = env.ledger().timestamp();
        if now >= bounty.deadline {
            return Err(Error::ClaimWindowClosed);
        }
        let by_key = DataKey::ClaimBy(bounty_id, claimant.clone());
        if let Some(existing_id) = get_persistent::<u32>(&env, &by_key) {
            let existing: Claim = get_persistent(&env, &DataKey::Claim(bounty_id, existing_id))
                .ok_or(Error::ClaimNotFound)?;
            if existing.status != ClaimStatus::Withdrawn {
                return Err(Error::DuplicateClaim);
            }
        }
        if bounty.claim_count >= max_claims_per_bounty(&env) {
            return Err(Error::TooManyClaims);
        }

        let claim_id = bounty.claim_count;
        let claim = Claim {
            claimant: claimant.clone(),
            proof_ref,
            submitted_at: now,
            status: ClaimStatus::Pending,
            evidence_hash,
            rejected_at: None,
        };
        set_persistent(&env, &DataKey::Claim(bounty_id, claim_id), &claim);
        set_persistent(&env, &by_key, &claim_id);

        bounty.claim_count += 1;
        bounty.pending_claims += 1;
        set_persistent(&env, &key, &bounty);

        // Index the claim under its claimant for profile lookups.
        let claims_key = DataKey::ClaimsOf(claimant.clone());
        let mut claims: soroban_sdk::Vec<(u64, u32)> =
            get_persistent(&env, &claims_key).unwrap_or_else(|| soroban_sdk::Vec::new(&env));
        if claims.len() >= MAX_CLAIMS_PER_CLAIMANT {
            return Err(Error::TooManyClaims);
        }
        claims.push_back((bounty_id, claim_id));
        set_persistent(&env, &claims_key, &claims);

        env.events()
            .publish((symbol_short!("claimed"), bounty_id), (claim_id, claimant));
        Ok(claim_id)
    }

    /// Reads back one claim on a bounty, if it exists.
    pub fn get_claim(env: Env, bounty_id: u64, claim_id: u32) -> Option<Claim> {
        env.storage()
            .persistent()
            .get(&DataKey::Claim(bounty_id, claim_id))
    }

    /// Looks up the claim ID `claimant` holds on a bounty, if any.
    pub fn get_claim_id(env: Env, bounty_id: u64, claimant: Address) -> Option<u32> {
        env.storage()
            .persistent()
            .get(&DataKey::ClaimBy(bounty_id, claimant))
    }

    /// Returns a page of the `(bounty_id, claim_id)` pairs claimed by
    /// `claimant`, in submission order.
    ///
    /// The per-claimant index is capped at [`MAX_CLAIMS_PER_CLAIMANT`]
    /// entries; once a claimant hits the cap, new claims are rejected with
    /// [`Error::TooManyClaims`]. Pagination is zero-based: `start` is the
    /// index of the first entry to return and `limit` is the maximum number
    /// of entries to return. If `start` is past the end of the index or
    /// `limit` is zero, an empty vector is returned. The result is the slice
    /// `[start, min(start + limit, len))`.
    pub fn get_claims_of(
        env: Env,
        claimant: Address,
        start: u32,
        limit: u32,
    ) -> soroban_sdk::Vec<(u64, u32)> {
        let claims: soroban_sdk::Vec<(u64, u32)> = env
            .storage()
            .persistent()
            .get(&DataKey::ClaimsOf(claimant))
            .unwrap_or_else(|| soroban_sdk::Vec::new(&env));

        let len = claims.len();
        let mut out = soroban_sdk::Vec::new(&env);
        if limit == 0 || start >= len {
            return out;
        }

        let end = start.saturating_add(limit).min(len);
        for i in start..end {
            out.push_back(claims.get(i).unwrap());
        }
        out
    }

    /// Returns a page of the bounty IDs created by `creator`, in creation
    /// order.
    ///
    /// The per-creator index is capped at [`MAX_BOUNTIES_PER_CREATOR`]
    /// entries; once a creator hits the cap, new bounties are rejected with
    /// [`Error::TooManyBounties`]. Pagination is zero-based: `start` is the
    /// index of the first entry to return and `limit` is the maximum number
    /// of entries to return. If `start` is past the end of the index or
    /// `limit` is zero, an empty vector is returned. The result is the slice
    /// `[start, min(start + limit, len))`.
    pub fn bounties_of(
        env: Env,
        creator: Address,
        start: u32,
        limit: u32,
    ) -> soroban_sdk::Vec<u64> {
        let bounties: soroban_sdk::Vec<u64> = env
            .storage()
            .persistent()
            .get(&DataKey::BountiesOf(creator))
            .unwrap_or_else(|| soroban_sdk::Vec::new(&env));

        let len = bounties.len();
        let mut out = soroban_sdk::Vec::new(&env);
        if limit == 0 || start >= len {
            return out;
        }

        let end = start.saturating_add(limit).min(len);
        for i in start..end {
            out.push_back(bounties.get(i).unwrap());
        }
        out
    }

    /// Allows a claimant to withdraw their own pending claim.
    pub fn withdraw_claim(
        env: Env,
        claimant: Address,
        bounty_id: u64,
        claim_id: u32,
    ) -> Result<(), Error> {
        claimant.require_auth();

        let key = DataKey::Bounty(bounty_id);
        let mut bounty: Bounty = get_persistent(&env, &key).ok_or(Error::BountyNotFound)?;

        let claim_key = DataKey::Claim(bounty_id, claim_id);
        let mut claim: Claim = get_persistent(&env, &claim_key).ok_or(Error::ClaimNotFound)?;

        if claim.claimant != claimant {
            return Err(Error::NotAuthorized);
        }
        if claim.status != ClaimStatus::Pending {
            return Err(Error::ClaimNotPending);
        }

        claim.status = ClaimStatus::Withdrawn;
        set_persistent(&env, &claim_key, &claim);
        bounty.pending_claims -= 1;
        set_persistent(&env, &key, &bounty);

        env.events().publish(
            (symbol_short!("withdrawn"), bounty_id),
            (claim_id, claimant),
        );
        Ok(())
    }

    /// Admin- or reviewer-only: marks a pending claim as rejected. The bounty
    /// stays open for other claims.
    pub fn reject_claim(
        env: Env,
        caller: Address,
        bounty_id: u64,
        claim_id: u32,
    ) -> Result<(), Error> {
        let caller = require_admin_or_reviewer(&env, caller)?;
        let (mut bounty, mut claim) = load_open_pending(&env, bounty_id, claim_id)?;

        claim.status = ClaimStatus::Rejected;
        claim.rejected_at = Some(env.ledger().timestamp());
        set_persistent(&env, &DataKey::Claim(bounty_id, claim_id), &claim);
        bounty.pending_claims -= 1;
        set_persistent(&env, &DataKey::Bounty(bounty_id), &bounty);

        env.events()
            .publish((symbol_short!("rejected"), bounty_id), (claim_id, caller));
        Ok(())
    }

    /// Admin- or reviewer-only: records an approval for a pending claim. Once
    /// the configured number of distinct approvals is reached the claim is
    /// released; otherwise the claim stays pending. A reviewer may only
    /// approve a given claim once.
    pub fn approve_claim(
        env: Env,
        caller: Address,
        bounty_id: u64,
        claim_id: u32,
    ) -> Result<(), Error> {
        let caller = require_admin_or_reviewer(&env, caller)?;

        if Self::is_paused(env.clone()) {
            return Err(Error::Paused);
        }

        let (_, claim) = load_open_pending(&env, bounty_id, claim_id)?;
        if claim.claimant == caller {
            return Err(Error::ReviewerIsClaimant);
        }

        let approvals_key = DataKey::Approvals(bounty_id, claim_id);
        let mut approvals: soroban_sdk::Vec<Address> = get_persistent(&env, &approvals_key)
            .unwrap_or_else(|| soroban_sdk::Vec::new(&env));
        for i in 0..approvals.len() {
            if approvals.get(i).unwrap() == caller {
                return Err(Error::AlreadyApproved);
            }
        }
        approvals.push_back(caller.clone());
        set_persistent(&env, &approvals_key, &approvals);

        let required = Self::get_approvals_required(env.clone());
        let valid_approvals = count_valid_approvals(&env, &approvals);
        env.events().publish(
            (symbol_short!("approved"), bounty_id),
            (claim_id, caller.clone(), valid_approvals),
        );

        if valid_approvals >= required {
            Self::release(env, caller, bounty_id, claim_id)?;
        }
        Ok(())
    }

    /// Admin- or reviewer-only: pays the locked funds to the chosen claim's
    /// claimant and closes the bounty. Works after the deadline too, so claims
    /// submitted in time can still be paid during the review window.
    pub fn release(env: Env, caller: Address, bounty_id: u64, claim_id: u32) -> Result<(), Error> {
        let caller = require_admin_or_reviewer(&env, caller)?;

        if Self::is_paused(env.clone()) {
            return Err(Error::Paused);
        }

        let (mut bounty, mut claim) = load_open_pending(&env, bounty_id, claim_id)?;
        if claim.claimant == caller {
            return Err(Error::ReviewerIsClaimant);
        }

        let required = Self::get_approvals_required(env.clone());
        if required > 1 {
            let approvals: soroban_sdk::Vec<Address> =
                get_persistent(&env, &DataKey::Approvals(bounty_id, claim_id))
                    .unwrap_or_else(|| soroban_sdk::Vec::new(&env));
            if count_valid_approvals(&env, &approvals) < required {
                return Err(Error::NotAuthorized);
            }
        }

        check_release_preconditions(&env, &bounty, bounty_id, claim_id)?;

        // State first, transfer last.
        claim.status = ClaimStatus::Accepted;
        set_persistent(&env, &DataKey::Claim(bounty_id, claim_id), &claim);
        bounty.status = BountyStatus::Released;
        bounty.pending_claims -= 1;
        set_persistent(&env, &DataKey::Bounty(bounty_id), &bounty);

        let drips_share = drips_share_amount(bounty.amount, bounty.drips_share_bps);
        let claimant_payout = bounty.amount - drips_share;

        let token_client = token::Client::new(&env, &bounty.token);
        token_client.transfer(
            &env.current_contract_address(),
            &claim.claimant,
            &claimant_payout,
        );
        transfer_drips_share(&env, &token_client, &bounty, drips_share);

        env.events().publish(
            (symbol_short!("released"), bounty_id),
            (
                claim_id,
                claim.claimant,
                claimant_payout,
                caller,
                drips_share,
            ),
        );
        Ok(())
    }

    /// Admin-only: splits the bounty payout across multiple claimants.
    /// `shares` is a vector of (claim_id, basis_points) that must sum to 10_000.
    /// Rounding remainder goes to the first share.
    pub fn release_split(
        env: Env,
        bounty_id: u64,
        shares: soroban_sdk::Vec<(u32, u32)>,
    ) -> Result<(), Error> {
        let admin = require_admin(&env)?;

        if Self::is_paused(env.clone()) {
            return Err(Error::Paused);
        }

        let key = DataKey::Bounty(bounty_id);
        let mut bounty: Bounty = get_persistent(&env, &key).ok_or(Error::BountyNotFound)?;
        if bounty.status != BountyStatus::Open {
            return Err(Error::BountyNotOpen);
        }

        // Validate shares sum to 10_000 and are distinct pending claims
        let mut total_bps: u32 = 0;
        let mut seen_claims = soroban_sdk::Vec::new(&env);
        for i in 0..shares.len() {
            let (claim_id, bps) = shares.get(i).unwrap();
            if bps == 0 {
                return Err(Error::InvalidShares);
            }
            total_bps = total_bps.checked_add(bps).ok_or(Error::InvalidShares)?;

            // Check for duplicates
            for j in 0..seen_claims.len() {
                if seen_claims.get(j).unwrap() == claim_id {
                    return Err(Error::InvalidShares);
                }
            }
            seen_claims.push_back(claim_id);

            // Verify claim is pending and not owned by the caller
            let claim: Claim = get_persistent(&env, &DataKey::Claim(bounty_id, claim_id))
                .ok_or(Error::ClaimNotFound)?;
            if claim.status != ClaimStatus::Pending {
                return Err(Error::ClaimNotPending);
            }
            if claim.claimant == admin {
                return Err(Error::ReviewerIsClaimant);
            }
        }

        if total_bps != 10_000 {
            return Err(Error::InvalidShares);
        }

        // Apply the same approval rules as `release`.
        check_approvals_required(&env, bounty_id, &shares)?;

        // The Drips share is taken off the top; the remaining amount is split
        // across the claimants so payouts plus the Drips share always equal
        // the bounty amount.
        let drips_share = drips_share_amount(bounty.amount, bounty.drips_share_bps);
        let distributable = bounty.amount - drips_share;

        // Calculate and distribute payouts
        let token_client = token::Client::new(&env, &bounty.token);
        let mut total_base: i128 = 0;
        for i in 0..shares.len() {
            let (_, bps) = shares.get(i).unwrap();
            total_base += (distributable * (bps as i128)) / 10_000;
        }
        let rounding_remainder = distributable - total_base;

        for i in 0..shares.len() {
            let (claim_id, bps) = shares.get(i).unwrap();
            let mut claim: Claim =
                get_persistent(&env, &DataKey::Claim(bounty_id, claim_id)).unwrap();

            let mut payout = (distributable * (bps as i128)) / 10_000;
            if i == 0 {
                // The first share receives the rounding remainder only.
                payout += rounding_remainder;
            }

            claim.status = ClaimStatus::Accepted;
            set_persistent(&env, &DataKey::Claim(bounty_id, claim_id), &claim);

            token_client.transfer(&env.current_contract_address(), &claim.claimant, &payout);

            env.events().publish(
                (symbol_short!("released"), bounty_id),
                (claim_id, claim.claimant.clone(), payout, admin.clone()),
            );
        }

        transfer_drips_share(&env, &token_client, &bounty, drips_share);

        bounty.status = BountyStatus::Released;
        bounty.pending_claims -= shares.len();
        set_persistent(&env, &key, &bounty);

        Ok(())
    }
}

// ------------------------------------------------------------------ helpers

fn stored_admin(env: &Env) -> Result<Address, Error> {
    env.storage()
        .instance()
        .get(&DataKey::Admin)
        .ok_or(Error::NotInitialized)
}

/// Reads the admin-configured review window from instance storage, falling
/// back to [`REVIEW_WINDOW_SECS`] when it has never been set.
fn review_window_secs(env: &Env) -> u64 {
    env.storage()
        .instance()
        .get(&DataKey::ReviewWindowSecs)
        .unwrap_or(REVIEW_WINDOW_SECS)
}

/// Reads the admin-configured claims-per-bounty cap from instance storage,
/// falling back to [`MAX_CLAIMS_PER_BOUNTY`] when it has never been set.
fn max_claims_per_bounty(env: &Env) -> u32 {
    env.storage()
        .instance()
        .get(&DataKey::MaxClaimsPerBounty)
        .unwrap_or(MAX_CLAIMS_PER_BOUNTY)
}

fn require_admin(env: &Env) -> Result<Address, Error> {
    let admin = stored_admin(env)?;
    admin.require_auth();
    bump_instance(env);
    Ok(admin)
}

/// Requires `caller`'s auth and checks it is either the stored admin or a
/// registered reviewer. Returns the caller on success.
fn require_admin_or_reviewer(env: &Env, caller: Address) -> Result<Address, Error> {
    caller.require_auth();
    let admin = stored_admin(env)?;
    if caller == admin {
        bump_instance(env);
        return Ok(caller);
    }
    let is_reviewer: bool = env
        .storage()
        .persistent()
        .get(&DataKey::Reviewer(caller.clone()))
        .unwrap_or(false);
    if !is_reviewer {
        return Err(Error::NotAuthorized);
    }
    bump_instance(env);
    Ok(caller)
}

/// Counts approvals that still count toward `approvals_required`: only the
/// admin and reviewers currently on the reviewer list are counted, so
/// approvals from removed reviewers are ignored.
fn count_valid_approvals(env: &Env, approvals: &soroban_sdk::Vec<Address>) -> u32 {
    let admin = stored_admin(env).ok();
    let mut count: u32 = 0;
    for i in 0..approvals.len() {
        let approver = approvals.get(i).unwrap();
        let is_admin = admin.as_ref().is_some_and(|a| *a == approver);
        let is_reviewer: bool = env
            .storage()
            .persistent()
            .get(&DataKey::Reviewer(approver))
            .unwrap_or(false);
        if is_admin || is_reviewer {
            count += 1;
        }
    }
    count
}

/// Checks the release preconditions shared by `release` and `release_split`:
/// the contract must not be paused and the configured number of distinct
/// reviewer approvals must have been recorded for the claim(s) being paid.
fn check_release_preconditions(
    env: &Env,
    bounty: &Bounty,
    bounty_id: u64,
    claim_id: u32,
) -> Result<(), Error> {
    if DepRaderRouter::is_paused(env.clone()) {
        return Err(Error::Paused);
    }
    let required = DepRaderRouter::get_approvals_required(env.clone());
    if required > 1 {
        let approvals: soroban_sdk::Vec<Address> =
            get_persistent(env, &DataKey::Approvals(bounty_id, claim_id))
                .unwrap_or_else(|| soroban_sdk::Vec::new(env));
        if count_valid_approvals(env, &approvals) < required {
            return Err(Error::NotAuthorized);
        }
    }
    let _ = bounty;
    Ok(())
}

/// Checks that every claim in a split release has the required number of
/// distinct reviewer approvals.
fn check_approvals_required(
    env: &Env,
    bounty_id: u64,
    shares: &soroban_sdk::Vec<(u32, u32)>,
) -> Result<(), Error> {
    let required = DepRaderRouter::get_approvals_required(env.clone());
    if required <= 1 {
        return Ok(());
    }
    for i in 0..shares.len() {
        let (claim_id, _) = shares.get(i).unwrap();
        let approvals: soroban_sdk::Vec<Address> =
            get_persistent(env, &DataKey::Approvals(bounty_id, claim_id))
                .unwrap_or_else(|| soroban_sdk::Vec::new(env));
        if count_valid_approvals(env, &approvals) < required {
            return Err(Error::NotAuthorized);
        }
    }
    Ok(())
}

/// Transfers the Drips share of a released bounty to its configured
/// destination, if any.
fn transfer_drips_share(
    env: &Env,
    token_client: &token::Client,
    bounty: &Bounty,
    drips_share: i128,
) {
    if drips_share > 0 {
        if let Some(destination) = bounty.drips_destination.clone() {
            token_client.transfer(&env.current_contract_address(), &destination, &drips_share);
        }
    }
}

/// Loads a bounty that must be `Open` and one of its claims that must be
/// `Pending` — the precondition shared by `reject_claim` and `release`.
fn load_open_pending(env: &Env, bounty_id: u64, claim_id: u32) -> Result<(Bounty, Claim), Error> {
    let bounty: Bounty =
        get_persistent(env, &DataKey::Bounty(bounty_id)).ok_or(Error::BountyNotFound)?;
    if bounty.status != BountyStatus::Open {
        return Err(Error::BountyNotOpen);
    }
    let claim: Claim =
        get_persistent(env, &DataKey::Claim(bounty_id, claim_id)).ok_or(Error::ClaimNotFound)?;
    if claim.status != ClaimStatus::Pending {
        return Err(Error::ClaimNotPending);
    }
    Ok((bounty, claim))
}

/// Validates the optional Drips share on a bounty: the share must not exceed
/// [`MAX_DRIPS_SHARE_BPS`], a non-zero share requires a destination, and a
/// zero share must not carry one.
fn check_drips_share(share_bps: u32, destination: &Option<Address>) -> Result<(), Error> {
    if share_bps > MAX_DRIPS_SHARE_BPS {
        return Err(Error::InvalidDripsShare);
    }
    if share_bps == 0 {
        if destination.is_some() {
            return Err(Error::InvalidDripsShare);
        }
    } else if destination.is_none() {
        return Err(Error::InvalidDripsShare);
    }
    Ok(())
}

/// Computes the Drips share of `amount` for `share_bps` basis points.
fn drips_share_amount(amount: i128, share_bps: u32) -> i128 {
    (amount * (share_bps as i128)) / (BPS_DENOMINATOR as i128)
}

fn check_ref(r: &String) -> Result<(), Error> {
    if r.is_empty() || r.len() > MAX_REF_LEN {
        return Err(Error::InvalidReference);
    }
    Ok(())
}

/// Validates the optional structured finding metadata on a bounty.
fn check_metadata(ecosystem: &Option<String>, package: &Option<String>) -> Result<(), Error> {
    if let Some(eco) = ecosystem {
        if eco.is_empty() || eco.len() > MAX_ECOSYSTEM_LEN {
            return Err(Error::InvalidReference);
        }
    }
    if let Some(pkg) = package {
        if pkg.is_empty() || pkg.len() > MAX_PACKAGE_LEN {
            return Err(Error::InvalidReference);
        }
    }
    Ok(())
}

fn bump_instance(env: &Env) {
    env.storage()
        .instance()
        .extend_ttl(INSTANCE_TTL_THRESHOLD, INSTANCE_TTL_EXTEND_TO);
}

/// Writes a persistent entry and extends its TTL so live bounties and
/// claims don't get archived mid-lifecycle.
fn set_persistent<V: IntoVal<Env, Val>>(env: &Env, key: &DataKey, value: &V) {
    env.storage().persistent().set(key, value);
    env.storage()
        .persistent()
        .extend_ttl(key, PERSISTENT_TTL_THRESHOLD, PERSISTENT_TTL_EXTEND_TO);
}

/// Reads a persistent entry inside a state-changing call, extending its TTL
/// if present. Public getters read without extending.
fn get_persistent<V: TryFromVal<Env, Val>>(env: &Env, key: &DataKey) -> Option<V> {
    let value = env.storage().persistent().get(key);
    if value.is_some() {
        env.storage().persistent().extend_ttl(
            key,
            PERSISTENT_TTL_THRESHOLD,
            PERSISTENT_TTL_EXTEND_TO,
        );
    }
    value
}

#[cfg(test)]
mod test;
