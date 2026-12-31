#![cfg(test)]

use super::*;
use soroban_sdk::{
    testutils::{storage::Persistent as _, Address as _, Ledger as _},
    token, Address, BytesN, Env,
};

const PRIZE: i128 = 500_000_000;

fn hash(env: &Env, value: u8) -> BytesN<32> {
    BytesN::from_array(env, &[value; 32])
}

fn set_ledger_sequence(env: &Env, sequence_number: u32) {
    env.ledger()
        .with_mut(|ledger| ledger.sequence_number = sequence_number);
}

fn assert_last_auth_is(env: &Env, expected: &Address) {
    let auths = env.auths();
    assert_eq!(auths.len(), 1);
    assert_eq!(auths[0].0, expected.clone());
}

struct Fixture {
    env: Env,
    vault_id: Address,
    token_id: Address,
    admin: Address,
    sponsor: Address,
    verifier: Address,
    winner: Address,
}

impl Fixture {
    fn new() -> Self {
        let env = Env::default();
        env.mock_all_auths();

        let admin = Address::generate(&env);
        let sponsor = Address::generate(&env);
        let verifier = Address::generate(&env);
        let winner = Address::generate(&env);
        let token_admin = Address::generate(&env);
        let token_id = env
            .register_stellar_asset_contract_v2(token_admin)
            .address();
        let vault_id = env.register(RushVault, (&admin, &verifier));

        let asset = token::StellarAssetClient::new(&env, &token_id);
        asset.mint(&sponsor, &PRIZE);

        Self {
            env,
            vault_id,
            token_id,
            admin,
            sponsor,
            verifier,
            winner,
        }
    }

    fn vault(&self) -> RushVaultClient<'_> {
        RushVaultClient::new(&self.env, &self.vault_id)
    }

    fn token(&self) -> token::TokenClient<'_> {
        token::TokenClient::new(&self.env, &self.token_id)
    }

    fn asset(&self) -> token::StellarAssetClient<'_> {
        token::StellarAssetClient::new(&self.env, &self.token_id)
    }

    fn fund(&self, campaign_id: &BytesN<32>, deadline_ledger: u32) {
        self.vault().fund(
            campaign_id,
            &self.sponsor,
            &self.token_id,
            &PRIZE,
            &hash(&self.env, 1),
            &deadline_ledger,
        );
        assert_last_auth_is(&self.env, &self.sponsor);
    }
}

#[test]
fn is_configured_by_its_deployment() {
    let fixture = Fixture::new();
    let config = fixture.vault().get_config();
    assert_eq!(config.admin, fixture.admin);
    assert_eq!(config.verifier, fixture.verifier);
}

#[test]
fn sponsor_funds_and_authorized_verifier_settles_once() {
    let fixture = Fixture::new();
    let campaign_id = hash(&fixture.env, 10);
    let result_hash = hash(&fixture.env, 11);

    fixture.fund(&campaign_id, 100);
    assert_eq!(fixture.token().balance(&fixture.sponsor), 0);
    assert_eq!(fixture.token().balance(&fixture.vault_id), PRIZE);

    let funded = fixture.vault().get_campaign(&campaign_id);
    assert_eq!(funded.sponsor, fixture.sponsor);
    assert_eq!(funded.verifier, fixture.verifier);
    assert!(funded.status == CampaignStatus::Funded);

    fixture.vault().settle(
        &campaign_id,
        &fixture.verifier,
        &fixture.winner,
        &result_hash,
    );
    assert_last_auth_is(&fixture.env, &fixture.verifier);

    assert_eq!(fixture.token().balance(&fixture.vault_id), 0);
    assert_eq!(fixture.token().balance(&fixture.winner), PRIZE);
    assert!(fixture.vault().get_campaign(&campaign_id).status == CampaignStatus::Settled);

    assert!(fixture
        .vault()
        .try_settle(
            &campaign_id,
            &fixture.verifier,
            &fixture.winner,
            &result_hash
        )
        .is_err());
    assert_eq!(fixture.token().balance(&fixture.winner), PRIZE);
}

#[test]
fn sponsor_can_refund_only_after_deadline_and_only_once() {
    let fixture = Fixture::new();
    let campaign_id = hash(&fixture.env, 20);
    fixture.fund(&campaign_id, 100);

    assert!(fixture
        .vault()
        .try_refund(&campaign_id, &fixture.sponsor)
        .is_err());
    assert_eq!(fixture.token().balance(&fixture.vault_id), PRIZE);

    set_ledger_sequence(&fixture.env, 101);
    fixture.vault().refund(&campaign_id, &fixture.sponsor);
    assert_last_auth_is(&fixture.env, &fixture.sponsor);

    assert_eq!(fixture.token().balance(&fixture.vault_id), 0);
    assert_eq!(fixture.token().balance(&fixture.sponsor), PRIZE);
    assert!(fixture.vault().get_campaign(&campaign_id).status == CampaignStatus::Refunded);

    assert!(fixture
        .vault()
        .try_refund(&campaign_id, &fixture.sponsor)
        .is_err());
    assert!(fixture
        .vault()
        .try_settle(
            &campaign_id,
            &fixture.verifier,
            &fixture.winner,
            &hash(&fixture.env, 21),
        )
        .is_err());
    assert_eq!(fixture.token().balance(&fixture.sponsor), PRIZE);
}

#[test]
fn funded_campaigns_keep_their_original_verifier_after_rotation() {
    let fixture = Fixture::new();
    let first_campaign = hash(&fixture.env, 30);
    fixture.fund(&first_campaign, 100);

    let next_verifier = Address::generate(&fixture.env);
    fixture.vault().set_verifier(&next_verifier);
    assert_last_auth_is(&fixture.env, &fixture.admin);
    assert_eq!(fixture.vault().get_config().verifier, next_verifier);
    assert_eq!(
        fixture.vault().get_campaign(&first_campaign).verifier,
        fixture.verifier
    );

    assert!(fixture
        .vault()
        .try_settle(
            &first_campaign,
            &next_verifier,
            &fixture.winner,
            &hash(&fixture.env, 31),
        )
        .is_err());
    fixture.vault().settle(
        &first_campaign,
        &fixture.verifier,
        &fixture.winner,
        &hash(&fixture.env, 31),
    );
    assert_last_auth_is(&fixture.env, &fixture.verifier);

    fixture.asset().mint(&fixture.sponsor, &PRIZE);
    let future_campaign = hash(&fixture.env, 32);
    fixture.fund(&future_campaign, 100);
    assert_eq!(
        fixture.vault().get_campaign(&future_campaign).verifier,
        next_verifier
    );
}

#[test]
fn rejects_an_unknown_campaign() {
    let f = Fixture::new();
    let missing = hash(&f.env, 0);
    assert_eq!(
        f.vault().try_get_campaign(&missing).err(),
        Some(Ok(Error::CampaignNotFound))
    );
    assert_eq!(
        f.vault()
            .try_settle(&missing, &f.verifier, &f.winner, &hash(&f.env, 1)),
        Err(Ok(Error::CampaignNotFound))
    );
    assert_eq!(
        f.vault().try_refund(&missing, &f.sponsor),
        Err(Ok(Error::CampaignNotFound))
    );
}

#[test]
fn nothing_moves_without_the_right_signature() {
    let f = Fixture::new();
    let id = hash(&f.env, 40);
    let vault = f.vault();

    // No signatures at all from here on.
    f.env.set_auths(&[]);
    assert!(vault
        .try_fund(&id, &f.sponsor, &f.token_id, &PRIZE, &hash(&f.env, 1), &100)
        .is_err());
    assert!(vault.try_set_verifier(&f.winner).is_err());
    assert_eq!(f.token().balance(&f.sponsor), PRIZE);

    f.env.mock_all_auths();
    f.fund(&id, 100);
    f.env.set_auths(&[]);
    assert!(vault
        .try_settle(&id, &f.verifier, &f.winner, &hash(&f.env, 2))
        .is_err());
    set_ledger_sequence(&f.env, 100);
    assert!(vault.try_refund(&id, &f.sponsor).is_err());
    assert_eq!(f.token().balance(&f.vault_id), PRIZE);
}

#[test]
fn only_the_recorded_verifier_and_sponsor_can_close_a_campaign() {
    let f = Fixture::new();
    let id = hash(&f.env, 41);
    f.fund(&id, 100);

    // Even the admin cannot redirect a funded prize.
    for stranger in [&f.admin, &f.sponsor, &f.winner] {
        assert_eq!(
            f.vault()
                .try_settle(&id, stranger, &f.winner, &hash(&f.env, 2)),
            Err(Ok(Error::UnauthorizedVerifier))
        );
    }
    set_ledger_sequence(&f.env, 100);
    for stranger in [&f.admin, &f.verifier, &f.winner] {
        assert_eq!(
            f.vault().try_refund(&id, stranger),
            Err(Ok(Error::UnauthorizedSponsor))
        );
    }
    assert_eq!(f.token().balance(&f.vault_id), PRIZE);
}

#[test]
fn settlement_and_refund_windows_never_overlap() {
    let f = Fixture::new();
    let id = hash(&f.env, 42);
    f.fund(&id, 100);

    // The last settlement ledger: refund is still closed.
    set_ledger_sequence(&f.env, 99);
    assert_eq!(
        f.vault().try_refund(&id, &f.sponsor),
        Err(Ok(Error::DeadlineNotReached))
    );

    // The first refund ledger: settlement is over.
    set_ledger_sequence(&f.env, 100);
    assert_eq!(
        f.vault()
            .try_settle(&id, &f.verifier, &f.winner, &hash(&f.env, 2)),
        Err(Ok(Error::DeadlinePassed))
    );
    f.vault().refund(&id, &f.sponsor);
    assert_eq!(f.token().balance(&f.sponsor), PRIZE);
}

#[test]
fn settles_on_the_last_ledger_before_the_deadline() {
    let f = Fixture::new();
    let id = hash(&f.env, 43);
    f.fund(&id, 100);
    set_ledger_sequence(&f.env, 99);
    f.vault()
        .settle(&id, &f.verifier, &f.winner, &hash(&f.env, 2));
    assert_eq!(f.token().balance(&f.winner), PRIZE);
}

#[test]
fn a_settled_campaign_cannot_be_refunded() {
    let f = Fixture::new();
    let id = hash(&f.env, 44);
    f.fund(&id, 100);
    f.vault()
        .settle(&id, &f.verifier, &f.winner, &hash(&f.env, 2));
    set_ledger_sequence(&f.env, 200);
    assert_eq!(
        f.vault().try_refund(&id, &f.sponsor),
        Err(Ok(Error::CampaignClosed))
    );
}

#[test]
fn rejects_bad_funding_parameters_without_taking_money() {
    let f = Fixture::new();
    let vault = f.vault();
    let id = hash(&f.env, 45);
    let manifest = hash(&f.env, 1);
    set_ledger_sequence(&f.env, 50);

    for amount in [0, -1] {
        assert_eq!(
            vault.try_fund(&id, &f.sponsor, &f.token_id, &amount, &manifest, &100),
            Err(Ok(Error::InvalidAmount))
        );
    }
    for deadline in [0, 49, 50, 50 + MAX_DEADLINE_LEDGERS + 1, u32::MAX] {
        assert_eq!(
            vault.try_fund(&id, &f.sponsor, &f.token_id, &PRIZE, &manifest, &deadline),
            Err(Ok(Error::InvalidDeadline))
        );
    }
    // More than the sponsor owns: the token refuses, and no record is left behind.
    assert!(vault
        .try_fund(&id, &f.sponsor, &f.token_id, &(PRIZE + 1), &manifest, &100)
        .is_err());
    assert_eq!(
        vault.try_get_campaign(&id).err(),
        Some(Ok(Error::CampaignNotFound))
    );
    assert_eq!(f.token().balance(&f.sponsor), PRIZE);
}

#[test]
fn a_campaign_id_is_funded_only_once() {
    let f = Fixture::new();
    let id = hash(&f.env, 46);
    f.fund(&id, 100);
    f.asset().mint(&f.sponsor, &PRIZE);
    let again = || {
        f.vault()
            .try_fund(&id, &f.sponsor, &f.token_id, &PRIZE, &hash(&f.env, 9), &200)
    };
    assert_eq!(again(), Err(Ok(Error::CampaignExists)));

    // Not even after it was settled.
    f.vault()
        .settle(&id, &f.verifier, &f.winner, &hash(&f.env, 2));
    assert_eq!(again(), Err(Ok(Error::CampaignExists)));
    assert_eq!(f.token().balance(&f.sponsor), PRIZE);
}

#[test]
fn campaigns_do_not_share_money() {
    let f = Fixture::new();
    let first = hash(&f.env, 47);
    let second = hash(&f.env, 48);
    f.fund(&first, 100);
    f.asset().mint(&f.sponsor, &PRIZE);
    f.fund(&second, 200);

    f.vault()
        .settle(&first, &f.verifier, &f.winner, &hash(&f.env, 2));
    assert_eq!(f.token().balance(&f.vault_id), PRIZE);
    assert!(f.vault().get_campaign(&second).status == CampaignStatus::Funded);
}

#[test]
fn the_vault_cannot_win_its_own_prize() {
    let f = Fixture::new();
    let id = hash(&f.env, 49);
    f.fund(&id, 100);
    assert_eq!(
        f.vault()
            .try_settle(&id, &f.verifier, &f.vault_id, &hash(&f.env, 2)),
        Err(Ok(Error::InvalidWinner))
    );
}

#[test]
fn a_record_outlives_its_deadline_so_the_sponsor_can_refund() {
    let f = Fixture::new();
    let id = hash(&f.env, 50);
    let deadline = f.env.ledger().sequence() + MAX_DEADLINE_LEDGERS;
    f.fund(&id, deadline);
    let ttl = f.env.as_contract(&f.vault_id, || {
        f.env
            .storage()
            .persistent()
            .get_ttl(&DataKey::Campaign(id.clone()))
    });
    assert!(ttl > MAX_DEADLINE_LEDGERS);
}
