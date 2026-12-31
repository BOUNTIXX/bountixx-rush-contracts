#![no_std]
//! Rush Vault: a sponsor-funded prize escrow for Bountixx Community Rush.
//!
//! Life of a campaign:
//!
//! ```text
//! fund ──> Funded ──(before the deadline, verifier signs)──> Settled
//!                 └─(at or after the deadline, sponsor signs)─> Refunded
//! ```
//!
//! The two exits never overlap: at any ledger either the verifier can settle or
//! the sponsor can refund, never both. The verifier is an authorized attester,
//! not a trustless oracle. It can choose the winner of a campaign it was
//! assigned to, but it cannot pay after the deadline, pay twice, or touch
//! a campaign assigned to another verifier, and every payout emits `Settled` with the
//! winner and the hash of the off-chain result.

use soroban_sdk::{
    contract, contracterror, contractevent, contractimpl, contracttype, token::TokenClient,
    Address, BytesN, Env,
};

/// Ledgers close about every five seconds.
const DAY_IN_LEDGERS: u32 = 17_280;

/// A prize cannot be locked for longer than this. It protects a sponsor from
/// a mistyped deadline and keeps the campaign inside the network's TTL limit.
pub const MAX_DEADLINE_LEDGERS: u32 = 120 * DAY_IN_LEDGERS;

/// How long a campaign record stays live after its deadline, so that a sponsor
/// has time to refund and explorers can read the outcome.
const RECORD_GRACE_LEDGERS: u32 = 30 * DAY_IN_LEDGERS;

#[contracterror]
#[derive(Copy, Clone, Debug, Eq, PartialEq, PartialOrd, Ord)]
#[repr(u32)]
pub enum Error {
    /// No campaign was funded under this ID.
    CampaignNotFound = 1,
    /// This campaign ID was already funded. IDs are never reused.
    CampaignExists = 2,
    /// The prize must be more than zero.
    InvalidAmount = 3,
    /// The deadline must be in the future and within `MAX_DEADLINE_LEDGERS`.
    InvalidDeadline = 4,
    /// Only the verifier recorded at funding time can settle.
    UnauthorizedVerifier = 5,
    /// Only the sponsor who funded the campaign can refund it.
    UnauthorizedSponsor = 6,
    /// The campaign was already settled or refunded.
    CampaignClosed = 7,
    /// The settlement window is over; only a refund is possible now.
    DeadlinePassed = 8,
    /// The sponsor cannot refund before the deadline.
    DeadlineNotReached = 9,
    /// The vault cannot be its own winner.
    InvalidWinner = 10,
}

#[contract]
pub struct RushVault;

#[contracttype]
#[derive(Clone, Eq, PartialEq)]
pub struct Config {
    pub admin: Address,
    pub verifier: Address,
}

#[contracttype]
#[derive(Clone, Eq, PartialEq)]
pub enum CampaignStatus {
    Funded,
    Settled,
    Refunded,
}

#[contracttype]
#[derive(Clone)]
pub struct Campaign {
    pub sponsor: Address,
    pub verifier: Address,
    pub token: Address,
    pub amount: i128,
    pub manifest_hash: BytesN<32>,
    pub deadline_ledger: u32,
    pub status: CampaignStatus,
}

#[contracttype]
#[derive(Clone)]
pub enum DataKey {
    Config,
    Campaign(BytesN<32>),
}

#[contractevent]
pub struct Funded {
    #[topic]
    pub campaign_id: BytesN<32>,
    pub amount: i128,
}

#[contractevent]
pub struct Settled {
    #[topic]
    pub campaign_id: BytesN<32>,
    pub winner: Address,
    pub result_hash: BytesN<32>,
}

#[contractevent]
pub struct Refunded {
    #[topic]
    pub campaign_id: BytesN<32>,
    pub sponsor: Address,
}

#[contractevent]
pub struct VerifierUpdated {
    #[topic]
    pub admin: Address,
    pub verifier: Address,
}

fn config(env: &Env) -> Config {
    // The constructor always writes the configuration, so a deployed vault has one.
    env.storage().instance().get(&DataKey::Config).unwrap()
}

fn campaign(env: &Env, campaign_id: &BytesN<32>) -> Result<Campaign, Error> {
    env.storage()
        .persistent()
        .get(&DataKey::Campaign(campaign_id.clone()))
        .ok_or(Error::CampaignNotFound)
}

fn save(env: &Env, campaign_id: &BytesN<32>, value: &Campaign) {
    env.storage()
        .persistent()
        .set(&DataKey::Campaign(campaign_id.clone()), value);
}

/// Keeps the campaign, and the vault itself, live until the refund window has
/// been open for a while.
fn extend_ttl(env: &Env, campaign_id: &BytesN<32>, deadline_ledger: u32) {
    let remaining = deadline_ledger.saturating_sub(env.ledger().sequence());
    let extend_to = (remaining + RECORD_GRACE_LEDGERS).min(env.storage().max_ttl());
    env.storage().persistent().extend_ttl(
        &DataKey::Campaign(campaign_id.clone()),
        extend_to,
        extend_to,
    );
    env.storage().instance().extend_ttl(extend_to, extend_to);
}

#[contractimpl]
impl RushVault {
    /// Runs once, in the same transaction as the deployment, so nobody can
    /// claim a vault between its deployment and its configuration.
    pub fn __constructor(env: Env, admin: Address, verifier: Address) {
        env.storage()
            .instance()
            .set(&DataKey::Config, &Config { admin, verifier });
    }

    /// Rotates the default verifier for campaigns funded after this update.
    /// Existing campaigns retain their verifier so their trust boundary cannot
    /// be changed after a sponsor locks funds and rules.
    pub fn set_verifier(env: Env, verifier: Address) {
        let mut cfg = config(&env);
        cfg.admin.require_auth();
        let admin = cfg.admin.clone();
        cfg.verifier = verifier.clone();
        env.storage().instance().set(&DataKey::Config, &cfg);
        VerifierUpdated { admin, verifier }.publish(&env);
    }

    /// Transfers a sponsor-funded prize into this contract and locks the
    /// campaign manifest before play starts.
    pub fn fund(
        env: Env,
        campaign_id: BytesN<32>,
        sponsor: Address,
        token: Address,
        amount: i128,
        manifest_hash: BytesN<32>,
        deadline_ledger: u32,
    ) -> Result<(), Error> {
        sponsor.require_auth();
        if amount <= 0 {
            return Err(Error::InvalidAmount);
        }
        let now = env.ledger().sequence();
        if deadline_ledger <= now || deadline_ledger - now > MAX_DEADLINE_LEDGERS {
            return Err(Error::InvalidDeadline);
        }
        if env
            .storage()
            .persistent()
            .has(&DataKey::Campaign(campaign_id.clone()))
        {
            return Err(Error::CampaignExists);
        }

        let campaign = Campaign {
            sponsor: sponsor.clone(),
            verifier: config(&env).verifier,
            token: token.clone(),
            amount,
            manifest_hash,
            deadline_ledger,
            status: CampaignStatus::Funded,
        };
        save(&env, &campaign_id, &campaign);
        extend_ttl(&env, &campaign_id, deadline_ledger);

        TokenClient::new(&env, &token).transfer(&sponsor, env.current_contract_address(), &amount);
        Funded {
            campaign_id,
            amount,
        }
        .publish(&env);
        Ok(())
    }

    /// Pays the whole prize to `winner`, once, before the deadline.
    ///
    /// The verifier recorded at funding time must authorize the call.
    /// `result_hash` is emitted as an auditable link to the signed off-chain
    /// result; no scoring logic runs on-chain.
    pub fn settle(
        env: Env,
        campaign_id: BytesN<32>,
        verifier: Address,
        winner: Address,
        result_hash: BytesN<32>,
    ) -> Result<(), Error> {
        verifier.require_auth();
        let mut stored = campaign(&env, &campaign_id)?;
        if verifier != stored.verifier {
            return Err(Error::UnauthorizedVerifier);
        }
        if stored.status != CampaignStatus::Funded {
            return Err(Error::CampaignClosed);
        }
        if env.ledger().sequence() >= stored.deadline_ledger {
            return Err(Error::DeadlinePassed);
        }
        if winner == env.current_contract_address() {
            return Err(Error::InvalidWinner);
        }

        // Close the campaign before moving money.
        stored.status = CampaignStatus::Settled;
        save(&env, &campaign_id, &stored);
        TokenClient::new(&env, &stored.token).transfer(
            &env.current_contract_address(),
            &winner,
            &stored.amount,
        );
        Settled {
            campaign_id,
            winner,
            result_hash,
        }
        .publish(&env);
        Ok(())
    }

    /// Returns an unresolved prize to its sponsor, once, at or after the
    /// deadline. An organizer cannot withdraw a live campaign early.
    pub fn refund(env: Env, campaign_id: BytesN<32>, sponsor: Address) -> Result<(), Error> {
        sponsor.require_auth();
        let mut stored = campaign(&env, &campaign_id)?;
        if sponsor != stored.sponsor {
            return Err(Error::UnauthorizedSponsor);
        }
        if stored.status != CampaignStatus::Funded {
            return Err(Error::CampaignClosed);
        }
        if env.ledger().sequence() < stored.deadline_ledger {
            return Err(Error::DeadlineNotReached);
        }

        stored.status = CampaignStatus::Refunded;
        save(&env, &campaign_id, &stored);
        TokenClient::new(&env, &stored.token).transfer(
            &env.current_contract_address(),
            &sponsor,
            &stored.amount,
        );
        Refunded {
            campaign_id,
            sponsor,
        }
        .publish(&env);
        Ok(())
    }

    pub fn get_campaign(env: Env, campaign_id: BytesN<32>) -> Result<Campaign, Error> {
        campaign(&env, &campaign_id)
    }

    /// Exposes the public contract configuration so clients can display the
    /// active default verifier for campaigns that have not been funded yet.
    pub fn get_config(env: Env) -> Config {
        config(&env)
    }
}

mod test;
