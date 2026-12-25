use super::{
    BountyStatus, ClaimStatus, DepRaderRouter, DepRaderRouterClient, Error,
    MAX_BOUNTY_DURATION_SECS, MAX_CLAIMS_PER_BOUNTY, MAX_DRIPS_SHARE_BPS, MAX_ECOSYSTEM_LEN,
    MAX_FUNDERS_PER_BOUNTY, MAX_PACKAGE_LEN, MAX_REF_LEN, MAX_REVIEW_WINDOW_SECS, REVIEW_WINDOW_SECS,
};
use soroban_sdk::{
    symbol_short,
    testutils::{Address as _, Events, Ledger},
    token::{StellarAssetClient, TokenClient},
    Address, Env, String, Symbol, TryFromVal,
};

const START: u64 = 1_000_000;
const DEADLINE: u64 = START + 30 * 24 * 60 * 60;
const AMOUNT: i128 = 400;

struct Setup<'a> {
    env: Env,
    client: DepRaderRouterClient<'a>,
    token: TokenClient<'a>,
    admin: Address,
    creator: Address,
}

/// Fresh env at ledger time `START` with an initialized router and a token
/// in which `creator` holds 1_000 units. All auths are mocked; tests that
/// care about *who* authorized a call check `env.auths()`.
fn setup<'a>() -> Setup<'a> {
    setup_with_token_allowlist(true)
}

fn setup_with_token_allowlist<'a>(allow_token: bool) -> Setup<'a> {
    let env = Env::default();
    env.mock_all_auths();
    env.ledger().set_timestamp(START);

    let admin = Address::generate(&env);
    let creator = Address::generate(&env);

    let token_admin = Address::generate(&env);
    let sac = env.register_stellar_asset_contract_v2(token_admin);
    let token = TokenClient::new(&env, &sac.address());
    StellarAssetClient::new(&env, &sac.address()).mint(&creator, &1_000);

    let contract_id = env.register(DepRaderRouter, ());
    let client = DepRaderRouterClient::new(&env, &contract_id);
    client.initialize(&admin);
    if allow_token {
        client.allow_token(&sac.address());
    }

    Setup {
        env,
        client,
        token,
        admin,
        creator,
    }
}

impl Setup<'_> {
    fn s(&self, v: &str) -> String {
        String::from_str(&self.env, v)
    }

    fn create(&self) -> u64 {
        self.client.create_bounty(
            &self.creator,
            &self.s("org/repo#123"),
            &Some(self.s("rust")),
            &Some(self.s("serde")),
            &Some(3),
            &AMOUNT,
            &self.token.address,
            &DEADLINE,
            &0,
            &None,
        )
    }

    fn create_with_meta(
        &self,
        issue_ref: &str,
        ecosystem: Option<&str>,
        package: Option<&str>,
        severity: Option<u32>,
    ) -> Result<u64, Error> {
        let ecosystem = ecosystem.map(|e| self.s(e));
        let package = package.map(|p| self.s(p));
        self.client
            .try_create_bounty(
                &self.creator,
                &self.s(issue_ref),
                &ecosystem,
                &package,
                &severity,
                &AMOUNT,
                &self.token.address,
                &DEADLINE,
                &0,
                &None,
            )
            .map_err(|e| e.unwrap())
    }

    fn add_reviewer(&self, reviewer: &Address) {
        self.client.add_reviewer(reviewer);
    }

    /// Create a bounty that routes `drips_share_bps` of the released amount
    /// to `drips_dest`.
    fn create_with_drips(&self, drips_share_bps: u32, drips_dest: &Address) -> u64 {
        self.client.create_bounty(
            &self.creator,
            &self.s("org/repo#123"),
            &Some(self.s("rust")),
            &Some(self.s("serde")),
            &Some(3),
            &AMOUNT,
            &self.token.address,
            &DEADLINE,
            &drips_share_bps,
            &(drips_share_bps > 0).then(|| drips_dest.clone()),
        )
    }

    fn claim(&self, bounty_id: u64) -> (Address, u32) {
        let claimant = Address::generate(&self.env);
        let id = self
            .client
            .submit_claim(&bounty_id, &claimant, &self.s("org/repo#123-pr-456"), &None);
        (claimant, id)
    }

    fn last_event_topic(&self) -> Symbol {
        let (_, topics, _) = self.env.events().all().last().expect("an event");
        Symbol::try_from_val(&self.env, &topics.get(0).unwrap()).unwrap()
    }

    /// The single address whose authorization the last invocation required.
    fn last_auth(&self) -> Address {
        let auths = self.env.auths();
        assert_eq!(auths.len(), 1, "expected exactly one authorizer");
        auths[0].0.clone()
    }
}

// --------------------------------------------------------------- initialize

#[test]
fn test_initialize_twice_fails() {
    let t = setup();
    let other = Address::generate(&t.env);
    assert_eq!(
        t.client.try_initialize(&other),
        Err(Ok(Error::AlreadyInitialized))
    );
    assert_eq!(t.client.get_admin(), Some(t.admin.clone()));
}

#[test]
fn test_create_requires_initialized_contract() {
    let env = Env::default();
    env.mock_all_auths();
    env.ledger().set_timestamp(START);
    let creator = Address::generate(&env);
    let token = env
        .register_stellar_asset_contract_v2(Address::generate(&env))
        .address();
    let client = DepRaderRouterClient::new(&env, &env.register(DepRaderRouter, ()));

    let result = client.try_create_bounty(
        &creator,
        &String::from_str(&env, "org/repo#1"),
        &None,
        &None,
        &None,
        &AMOUNT,
        &token,
        &DEADLINE,
        &0,
        &None,
    );
    assert_eq!(result, Err(Ok(Error::NotInitialized)));
}

#[test]
fn test_version_returns_crate_version() {
    let t = setup();
    assert_eq!(
        t.client.version(),
        String::from_str(&t.env, env!("CARGO_PKG_VERSION"))
    );
}

#[test]
fn test_admin_can_pause_and_resume_bounty_operations() {
    let t = setup();
    assert!(!t.client.is_paused());

    t.client.set_paused(&true);
    assert!(t.client.is_paused());
    assert_eq!(
        t.client.try_create_bounty(
            &t.creator,
            &t.s("org/repo#paused"),
            &None,
            &None,
            &None,
            &AMOUNT,
            &t.token.address,
            &DEADLINE,
            &0,
            &None,
        ),
        Err(Ok(Error::Paused))
    );

    t.client.set_paused(&false);
    assert!(!t.client.is_paused());
    assert_eq!(t.create(), 1);
}

// ------------------------------------------------------------ create_bounty

#[test]
fn test_create_bounty_locks_funds_and_assigns_ids() {
    let t = setup();

    let first = t.create();
    assert_eq!(t.last_event_topic(), symbol_short!("created"));
    let second = t.create();

    assert_eq!((first, second), (1, 2));
    assert_eq!(t.client.bounty_count(), 2);
    assert_eq!(t.token.balance(&t.creator), 1_000 - 2 * AMOUNT);
    assert_eq!(t.token.balance(&t.client.address), 2 * AMOUNT);

    let bounty = t.client.get_bounty(&first).expect("bounty should exist");
    assert_eq!(bounty.creator, t.creator);
    assert_eq!(bounty.issue_ref, t.s("org/repo#123"));
    assert_eq!(bounty.ecosystem, Some(t.s("rust")));
    assert_eq!(bounty.package, Some(t.s("serde")));
    assert_eq!(bounty.severity, Some(3));
    assert_eq!(bounty.amount, AMOUNT);
    assert_eq!(bounty.token, t.token.address);
    assert_eq!(bounty.status, BountyStatus::Open);
    assert_eq!(bounty.created_at, START);
    assert_eq!(bounty.deadline, DEADLINE);
    assert_eq!(bounty.claim_count, 0);
}

#[test]
fn test_create_bounty_requires_creator_auth() {
    let t = setup();
    t.create();
    assert_eq!(t.last_auth(), t.creator);
}

#[test]
fn test_create_bounty_rejects_bad_input() {
    let t = setup();
    let create = |r: &str, amount: i128, deadline: u64| {
        t.client.try_create_bounty(
            &t.creator,
            &t.s(r),
            &None,
            &None,
            &None,
            &amount,
            &t.token.address,
            &deadline,
            &0,
            &None,
        )
    };

    assert_eq!(create("x", 0, DEADLINE), Err(Ok(Error::InvalidAmount)));
    assert_eq!(create("x", -5, DEADLINE), Err(Ok(Error::InvalidAmount)));
    assert_eq!(
        create("", AMOUNT, DEADLINE),
        Err(Ok(Error::InvalidReference))
    );
    let long = "a".repeat(257);
    assert_eq!(
        create(&long, AMOUNT, DEADLINE),
        Err(Ok(Error::InvalidReference))
    );
    assert_eq!(create("x", AMOUNT, START), Err(Ok(Error::InvalidDeadline)));
    assert_eq!(
        create("x", AMOUNT, START + MAX_BOUNTY_DURATION_SECS + 1),
        Err(Ok(Error::InvalidDeadline))
    );

    // Nothing was locked and no ID was consumed.
    assert_eq!(t.token.balance(&t.client.address), 0);
    assert_eq!(t.client.bounty_count(), 0);
}

// ------------------------------------------------ structured metadata (#117)

#[test]
fn test_create_bounty_stores_structured_metadata() {
    let t = setup();
    let id = t
        .create_with_meta("org/repo#7", Some("npm"), Some("lodash"), Some(9))
        .unwrap();

    let bounty = t.client.get_bounty(&id).unwrap();
    assert_eq!(bounty.issue_ref, t.s("org/repo#7"));
    assert_eq!(bounty.ecosystem, Some(t.s("npm")));
    assert_eq!(bounty.package, Some(t.s("lodash")));
    assert_eq!(bounty.severity, Some(9));
}

#[test]
fn test_create_bounty_metadata_is_optional() {
    let t = setup();
    let id = t.create_with_meta("org/repo#8", None, None, None).unwrap();

    let bounty = t.client.get_bounty(&id).unwrap();
    assert_eq!(bounty.ecosystem, None);
    assert_eq!(bounty.package, None);
    assert_eq!(bounty.severity, None);
}

#[test]
fn test_create_bounty_rejects_empty_metadata() {
    let t = setup();
    assert_eq!(
        t.create_with_meta("org/repo#9", Some(""), None, None),
        Err(Error::InvalidMetadata)
    );
    assert_eq!(
        t.create_with_meta("org/repo#9", None, Some(""), None),
        Err(Error::InvalidMetadata)
    );
    assert_eq!(t.client.bounty_count(), 0);
}

#[test]
fn test_create_bounty_rejects_overlong_metadata() {
    let t = setup();

    let long_eco = "e".repeat(MAX_ECOSYSTEM_LEN + 1);
    assert_eq!(
        t.create_with_meta("org/repo#10", Some(&long_eco), None, None),
        Err(Error::InvalidReference)
    );

    let long_pkg = "p".repeat(MAX_PACKAGE_LEN + 1);
    assert_eq!(
        t.create_with_meta("org/repo#10", None, Some(&long_pkg), None),
        Err(Error::InvalidMetadata)
    );
    assert_eq!(t.client.bounty_count(), 0);
}

#[test]
fn test_create_bounty_still_validates_issue_ref() {
    let t = setup();
    assert_eq!(
        t.create_with_meta("", Some("go"), None, None),
        Err(Error::InvalidReference)
    );
    let long = "a".repeat(257);
    assert_eq!(
        t.create_with_meta(&long, Some("go"), None, None),
        Err(Error::InvalidReference)
    );
}

// ------------------------------------------------------------ reviewers

#[test]
fn test_admin_can_grant_and_revoke_reviewer() {
    let t = setup();
    let reviewer = Address::generate(&t.env);

    assert!(!t.client.is_reviewer(&reviewer));

    t.client.add_reviewer(&reviewer);
    assert_eq!(t.last_auth(), t.admin);
    assert!(t.client.is_reviewer(&reviewer));

    t.client.remove_reviewer(&reviewer);
    assert_eq!(t.last_auth(), t.admin);
    assert!(!t.client.is_reviewer(&reviewer));
}

#[test]
fn test_non_admin_cannot_grant_or_revoke_reviewer() {
    let t = setup();
    let reviewer = Address::generate(&t.env);

    t.env.set_auths(&[]);
    assert!(t.client.try_add_reviewer(&reviewer).is_err());
    assert!(!t.client.is_reviewer(&reviewer));

    t.env.mock_all_auths();
    t.client.add_reviewer(&reviewer);
    t.env.set_auths(&[]);
    assert!(t.client.try_remove_reviewer(&reviewer).is_err());
    assert!(t.client.is_reviewer(&reviewer));
}

// ------------------------------------------------------------- submit_claim

#[test]
fn test_submit_claim_records_without_moving_funds() {
    let t = setup();
    let bounty_id = t.create();
    let (claimant, claim_id) = t.claim(bounty_id);

    assert_eq!(claim_id, 0);
    assert_eq!(t.last_auth(), claimant);
    assert_eq!(t.last_event_topic(), symbol_short!("claimed"));
    assert_eq!(t.token.balance(&t.client.address), AMOUNT);

    let claim = t.client.get_claim(&bounty_id, &claim_id).unwrap();
    assert_eq!(claim.claimant, claimant);
    assert_eq!(claim.proof_ref, t.s("org/repo#123-pr-456"));
    assert_eq!(claim.submitted_at, START);
    assert_eq!(claim.status, ClaimStatus::Pending);
    assert_eq!(claim.evidence_hash, None);
    assert_eq!(t.client.get_claim_id(&bounty_id, &claimant), Some(claim_id));

    let bounty = t.client.get_bounty(&bounty_id).unwrap();
    assert_eq!((bounty.claim_count, bounty.pending_claims), (1, 1));
}

#[test]
fn test_submit_claim_stores_evidence_hash() {
    let t = setup();
    let bounty_id = t.create();
    let claimant = Address::generate(&t.env);
    let hash = soroban_sdk::BytesN::from_array(&t.env, &[7; 32]);

    let claim_id = t.client.submit_claim(
        &bounty_id,
        &claimant,
        &t.s("org/repo#123-pr-456"),
        &Some(hash.clone()),
    );

    let claim = t.client.get_claim(&bounty_id, &claim_id).unwrap();
    assert_eq!(claim.evidence_hash, Some(hash));
}

#[test]
fn test_multiple_claimants_can_claim_one_bounty() {
    let t = setup();
    let bounty_id = t.create();
    let (_, a) = t.claim(bounty_id);
    let (_, b) = t.claim(bounty_id);
    let (_, c) = t.claim(bounty_id);

    assert_eq!((a, b, c), (0, 1, 2));
    assert_eq!(t.client.get_bounty(&bounty_id).unwrap().pending_claims, 3);
}

#[test]
fn test_submit_claim_rejects_duplicates_and_bad_input() {
    let t = setup();
    let bounty_id = t.create();
    let (claimant, _) = t.claim(bounty_id);

    assert_eq!(
        t.client
            .try_submit_claim(&bounty_id, &claimant, &t.s("again"), &None),
        Err(Ok(Error::DuplicateClaim))
    );
    let someone = Address::generate(&t.env);
    assert_eq!(
        t.client
            .try_submit_claim(&bounty_id, &someone, &t.s(""), &None),
        Err(Ok(Error::InvalidReference))
    );
    assert_eq!(
        t.client.try_submit_claim(&999, &someone, &t.s("pr"), &None),
        Err(Ok(Error::BountyNotFound))
    );
    assert!(t.client.get_claim(&999, &0).is_none());
}

#[test]
fn test_creator_cannot_claim_own_bounty() {
    let t = setup();
    let bounty_id = t.create();

    assert_eq!(
        t.client
            .try_submit_claim(
                &bounty_id,
                &t.creator,
                &t.s("org/repo#123-pr-456"),
                &None,
            ),
        Err(Ok(Error::CreatorCannotClaim))
    );

    // Nothing was recorded and no claim ID was consumed.
    let bounty = t.client.get_bounty(&bounty_id).unwrap();
    assert_eq!((bounty.claim_count, bounty.pending_claims), (0, 0));
    assert!(t.client.get_claim(&bounty_id, &0).is_none());
    assert_eq!(t.client.get_claim_id(&bounty_id, &t.creator), None);

    // Other claimants are unaffected.
    let (_, claim_id) = t.claim(bounty_id);
    assert_eq!(claim_id, 0);
}

#[test]
fn test_submit_claim_after_deadline_fails() {
    let t = setup();
    let bounty_id = t.create();
    t.env.ledger().set_timestamp(DEADLINE);

    let claimant = Address::generate(&t.env);
    assert_eq!(
        t.client
            .try_submit_claim(&bounty_id, &claimant, &t.s("late")),
        Err(Ok(Error::ClaimWindowClosed))
    );
}

#[test]
fn test_submit_claim_is_capped_per_bounty() {
    let t = setup();
    let bounty_id = t.create();
    for _ in 0..MAX_CLAIMS_PER_BOUNTY {
        t.claim(bounty_id);
    }
    let one_more = Address::generate(&t.env);
    assert_eq!(
        t.client.try_submit_claim(&bounty_id, &one_more, &t.s("pr")),
        Err(Ok(Error::TooManyClaims))
    );
}

// ------------------------------------------------------- claims_of index

#[test]
fn test_claims_of_indexes_across_bounties() {
    let t = setup();
    let claimant = Address::generate(&t.env);

    let mut expected = soroban_sdk::Vec::new(&t.env);
    for i in 0..3u64 {
        let bounty_id = t.create();
        let claim_id = t
            .client
            .submit_claim(&bounty_id, &claimant, &t.s("org/repo#123-pr-456"));
        expected.push_back((bounty_id, claim_id));
        // Interleave another claimant so the index is per-claimant.
        let other = Address::generate(&t.env);
        t.client
            .submit_claim(&bounty_id, &other, &t.s("org/repo#123-pr-789"));
        assert_eq!(i, bounty_id - 1);
    }

    let claims = t.client.get_claims_of(&claimant, &0, &10);
    assert_eq!(claims, expected);

    // A claimant with no claims gets an empty vec.
    let stranger = Address::generate(&t.env);
    assert_eq!(t.client.get_claims_of(&stranger, &0, &10).len(), 0);
}

#[test]
fn test_claims_of_pagination() {
    let t = setup();
    let claimant = Address::generate(&t.env);

    let mut expected = soroban_sdk::Vec::new(&t.env);
    for _ in 0..5u64 {
        let bounty_id = t.create();
        let claim_id = t
            .client
            .submit_claim(&bounty_id, &claimant, &t.s("org/repo#123-pr-456"));
        expected.push_back((bounty_id, claim_id));
    }

    // Slice in the middle.
    let page = t.client.get_claims_of(&claimant, &1, &2);
    assert_eq!(page.len(), 2);
    assert_eq!(page.get(0).unwrap(), expected.get(1).unwrap());
    assert_eq!(page.get(1).unwrap(), expected.get(2).unwrap());

    // Limit larger than the remainder clamps to what's left.
    let tail = t.client.get_claims_of(&claimant, &3, &10);
    assert_eq!(tail.len(), 2);
    assert_eq!(tail.get(0).unwrap(), expected.get(3).unwrap());
    assert_eq!(tail.get(1).unwrap(), expected.get(4).unwrap());

    // Out-of-range start yields an empty vec.
    assert_eq!(t.client.get_claims_of(&claimant, &5, &10).len(), 0);
    assert_eq!(t.client.get_claims_of(&claimant, &100, &10).len(), 0);

    // Zero limit yields an empty vec.
    assert_eq!(t.client.get_claims_of(&claimant, &0, &0).len(), 0);
}

#[test]
fn test_claims_of_is_capped_per_claimant() {
    let t = setup();
    let claimant = Address::generate(&t.env);

    // Spread the claims across several bounties so the per-bounty cap is
    // never the limiting factor.
    let mut bounties = soroban_sdk::Vec::new(&t.env);
    while (bounties.len() as u32) * MAX_CLAIMS_PER_BOUNTY < MAX_CLAIMS_PER_CLAIMANT {
        bounties.push_back(t.create());
    }

    let mut submitted = 0u32;
    'outer: for bounty_id in bounties.iter() {
        for _ in 0..MAX_CLAIMS_PER_BOUNTY {
            if submitted == MAX_CLAIMS_PER_CLAIMANT {
                break 'outer;
            }
            t.client
                .submit_claim(&bounty_id, &claimant, &t.s("org/repo#123-pr-456"));
            submitted += 1;
        }
    }
    assert_eq!(submitted, MAX_CLAIMS_PER_CLAIMANT);
    assert_eq!(
        t.client
            .get_claims_of(&claimant, &0, &MAX_CLAIMS_PER_CLAIMANT)
            .len(),
        MAX_CLAIMS_PER_CLAIMANT
    );

    // One more claim on a fresh bounty is rejected by the claimant cap.
    let extra_bounty = t.create();
    assert_eq!(
        t.client
            .try_submit_claim(&extra_bounty, &claimant, &t.s("org/repo#123-pr-456")),
        Err(Ok(Error::TooManyClaims))
    );
}

// ------------------------------------------------------- bounties_of index

#[test]
fn test_bounties_of_empty_for_unknown_creator() {
    let t = setup();
    let stranger = Address::generate(&t.env);

    // No bounties at all.
    assert_eq!(t.client.bounties_of(&stranger, &0, &10).len(), 0);

    // Bounties exist, but belong to someone else.
    t.create();
    t.create();
    assert_eq!(t.client.bounties_of(&stranger, &0, &10).len(), 0);
}

#[test]
fn test_bounties_of_returns_single_page_in_creation_order() {
    let t = setup();
    let first = t.create();
    let second = t.create();
    let third = t.create();

    let page = t.client.bounties_of(&t.creator, &0, &10);
    assert_eq!(page.len(), 3);
    assert_eq!(page.get(0).unwrap(), first);
    assert_eq!(page.get(1).unwrap(), second);
    assert_eq!(page.get(2).unwrap(), third);
}

#[test]
fn test_bounties_of_pagination() {
    let t = setup();
    let mut expected = soroban_sdk::Vec::new(&t.env);
    for _ in 0..5u64 {
        expected.push_back(t.create());
    }

    // Walk the whole index two at a time.
    let mut walked = soroban_sdk::Vec::new(&t.env);
    let mut start = 0u32;
    while start < 5 {
        let page = t.client.bounties_of(&t.creator, &start, &2);
        assert!(page.len() <= 2);
        for id in page.iter() {
            walked.push_back(id);
        }
        start += 2;
    }
    assert_eq!(walked, expected);

    // Slice in the middle.
    let page = t.client.bounties_of(&t.creator, &1, &2);
    assert_eq!(page.len(), 2);
    assert_eq!(page.get(0).unwrap(), expected.get(1).unwrap());
    assert_eq!(page.get(1).unwrap(), expected.get(2).unwrap());

    // Limit larger than the remainder clamps to what's left.
    let tail = t.client.bounties_of(&t.creator, &3, &10);
    assert_eq!(tail.len(), 2);
    assert_eq!(tail.get(0).unwrap(), expected.get(3).unwrap());
    assert_eq!(tail.get(1).unwrap(), expected.get(4).unwrap());

    // Out-of-range start yields an empty vec.
    assert_eq!(t.client.bounties_of(&t.creator, &5, &10).len(), 0);
    assert_eq!(t.client.bounties_of(&t.creator, &100, &10).len(), 0);

    // Zero limit yields an empty vec.
    assert_eq!(t.client.bounties_of(&t.creator, &0, &0).len(), 0);
}

#[test]
fn test_bounties_of_is_per_creator() {
    let t = setup();
    let other = Address::generate(&t.env);
    StellarAssetClient::new(&t.env, &t.token.address).mint(&other, &1_000);

    let mine = t.create();
    let theirs = t.client.create_bounty(
        &other,
        &t.s("org/repo#456"),
        &None,
        &None,
        &None,
        &AMOUNT,
        &t.token.address,
        &DEADLINE,
        &0,
        &None,
    );
    let mine_again = t.create();

    let mine_page = t.client.bounties_of(&t.creator, &0, &10);
    assert_eq!(mine_page.len(), 2);
    assert_eq!(mine_page.get(0).unwrap(), mine);
    assert_eq!(mine_page.get(1).unwrap(), mine_again);

    let theirs_page = t.client.bounties_of(&other, &0, &10);
    assert_eq!(theirs_page.len(), 1);
    assert_eq!(theirs_page.get(0).unwrap(), theirs);
}

// ------------------------------------------------------ reject / release

#[test]
fn test_release_pays_chosen_claim() {
    let t = setup();
    let bounty_id = t.create();
    let (_, first) = t.claim(bounty_id);
    let (winner, second) = t.claim(bounty_id);

    t.client.release(&t.admin, &bounty_id, &second);
    assert_eq!(t.last_auth(), t.admin);
    assert_eq!(t.last_event_topic(), symbol_short!("released"));

    assert_eq!(t.token.balance(&winner), AMOUNT);
    assert_eq!(t.token.balance(&t.client.address), 0);
    let bounty = t.client.get_bounty(&bounty_id).unwrap();
    assert_eq!(bounty.status, BountyStatus::Released);
    assert_eq!(
        t.client.get_claim(&bounty_id, &second).unwrap().status,
        ClaimStatus::Accepted
    );
    // The other claim was never decided on, and now can't be.
    assert_eq!(
        t.client.get_claim(&bounty_id, &first).unwrap().status,
        ClaimStatus::Pending
    );
    assert_eq!(
        t.client.try_release(&t.admin, &bounty_id, &first),
        Err(Ok(Error::BountyNotOpen))
    );
}

#[test]
fn test_squatted_claim_can_be_rejected_and_real_claim_paid() {
    // The scenario the old single-claim design couldn't handle: a junk
    // claim lands first, the real finder claims second.
    let t = setup();
    let bounty_id = t.create();
    let (squatter, junk) = t.claim(bounty_id);
    let (finder, real) = t.claim(bounty_id);

    t.client.reject_claim(&t.admin, &bounty_id, &junk);
    assert_eq!(t.last_auth(), t.admin);
    assert_eq!(t.last_event_topic(), symbol_short!("rejected"));
    assert_eq!(
        t.client.get_claim(&bounty_id, &junk).unwrap().status,
        ClaimStatus::Rejected
    );
    assert_eq!(t.client.get_bounty(&bounty_id).unwrap().pending_claims, 1);

    // A rejected claim can't be paid or re-submitted.
    assert_eq!(
        t.client.try_release(&t.admin, &bounty_id, &junk),
        Err(Ok(Error::ClaimNotPending))
    );
    assert_eq!(
        t.client
            .try_submit_claim(&bounty_id, &squatter, &t.s("retry")),
        Err(Ok(Error::DuplicateClaim))
    );

    t.client.release(&t.admin, &bounty_id, &real);
    assert_eq!(t.token.balance(&finder), AMOUNT);
    assert_eq!(t.token.balance(&squatter), 0);
}

#[test]
fn test_release_works_during_review_window() {
    let t = setup();
    let bounty_id = t.create();
    let (claimant, claim_id) = t.claim(bounty_id);

    t.env.ledger().set_timestamp(DEADLINE + 60);
    t.client.release(&t.admin, &bounty_id, &claim_id);
    assert_eq!(t.token.balance(&claimant), AMOUNT);
}

#[test]
fn test_release_and_reject_errors() {
    let t = setup();
    let bounty_id = t.create();

    assert_eq!(
        t.client.try_release(&t.admin, &bounty_id, &0),
        Err(Ok(Error::ClaimNotFound))
    );
    assert_eq!(
        t.client.try_reject_claim(&t.admin, &bounty_id, &0),
        Err(Ok(Error::ClaimNotFound))
    );
    assert_eq!(
        t.client.try_release(&t.admin, &999, &0),
        Err(Ok(Error::BountyNotFound))
    );

    let (_, claim_id) = t.claim(bounty_id);
    t.client.release(&t.admin, &bounty_id, &claim_id);
    assert_eq!(
        t.client.try_release(&t.admin, &bounty_id, &claim_id),
        Err(Ok(Error::BountyNotOpen))
    );
}

#[test]
fn test_release_without_admin_auth_fails() {
    let t = setup();
    let bounty_id = t.create();
    let (claimant, claim_id) = t.claim(bounty_id);

    // Drop the blanket auth mock: nobody has signed anything.
    t.env.set_auths(&[]);
    assert!(t
        .client
        .try_release(&t.admin, &bounty_id, &claim_id)
        .is_err());
    assert!(t
        .client
        .try_reject_claim(&t.admin, &bounty_id, &claim_id)
        .is_err());

    assert_eq!(t.token.balance(&claimant), 0);
    assert_eq!(t.token.balance(&t.client.address), AMOUNT);
    assert_eq!(
        t.client.get_bounty(&bounty_id).unwrap().status,
        BountyStatus::Open
    );
}

// ------------------------------------------------------------ cancel_bounty

#[test]
fn test_admin_can_cancel_any_time() {
    let t = setup();
    let bounty_id = t.create();
    t.claim(bounty_id);

    t.client.cancel_bounty(&t.admin, &bounty_id);
    assert_eq!(t.last_event_topic(), symbol_short!("cancelled"));
    assert_eq!(t.token.balance(&t.creator), 1_000);
    assert_eq!(
        t.client.get_bounty(&bounty_id).unwrap().status,
        BountyStatus::Cancelled
    );

    // A cancelled bounty takes no more claims and can't be paid.
    let late = Address::generate(&t.env);
    assert_eq!(
        t.client.try_submit_claim(&bounty_id, &late, &t.s("pr")),
        Err(Ok(Error::BountyNotOpen))
    );
    assert_eq!(
        t.client.try_release(&t.admin, &bounty_id, &0),
        Err(Ok(Error::BountyNotOpen))
    );
    assert_eq!(
        t.client.try_cancel_bounty(&t.admin, &bounty_id),
        Err(Ok(Error::BountyNotOpen))
    );
}

#[test]
fn test_creator_cannot_cancel_before_deadline() {
    let t = setup();
    let bounty_id = t.create();
    assert_eq!(
        t.client.try_cancel_bounty(&t.creator, &bounty_id),
        Err(Ok(Error::CancelTooEarly))
    );
}

#[test]
fn test_creator_can_cancel_after_deadline_with_no_pending_claims() {
    let t = setup();
    let bounty_id = t.create();
    let (_, junk) = t.claim(bounty_id);
    t.client.reject_claim(&t.admin, &bounty_id, &junk);

    t.env.ledger().set_timestamp(DEADLINE);
    t.client.cancel_bounty(&t.creator, &bounty_id);
    assert_eq!(t.last_auth(), t.creator);
    assert_eq!(t.token.balance(&t.creator), 1_000);
}

#[test]
fn test_pending_claim_holds_funds_until_review_window_ends() {
    let t = setup();
    let bounty_id = t.create();
    t.claim(bounty_id);

    t.env.ledger().set_timestamp(DEADLINE);
    assert_eq!(
        t.client.try_cancel_bounty(&t.creator, &bounty_id),
        Err(Ok(Error::CancelTooEarly))
    );

    t.env
        .ledger()
        .set_timestamp(DEADLINE + REVIEW_WINDOW_SECS - 1);
    assert_eq!(
        t.client.try_cancel_bounty(&t.creator, &bounty_id),
        Err(Ok(Error::CancelTooEarly))
    );

    // Admin never reviewed: the creator gets the funds back.
    t.env.ledger().set_timestamp(DEADLINE + REVIEW_WINDOW_SECS);
    t.client.cancel_bounty(&t.creator, &bounty_id);
    assert_eq!(t.token.balance(&t.creator), 1_000);
}

#[test]
fn test_stranger_cannot_cancel() {
    let t = setup();
    let bounty_id = t.create();
    t.env.ledger().set_timestamp(DEADLINE + REVIEW_WINDOW_SECS);

    let stranger = Address::generate(&t.env);
    assert_eq!(
        t.client.try_cancel_bounty(&stranger, &bounty_id),
        Err(Ok(Error::NotAuthorized))
    );
    assert_eq!(t.token.balance(&t.client.address), AMOUNT);
}

// ----------------------------------------------------------- admin rotation

#[test]
fn test_admin_rotation_is_two_step() {
    let t = setup();
    let new_admin = Address::generate(&t.env);

    assert_eq!(t.client.try_accept_admin(), Err(Ok(Error::NoPendingAdmin)));

    t.client.propose_admin(&new_admin);
    assert_eq!(t.last_auth(), t.admin);
    // Proposing alone changes nothing.
    assert_eq!(t.client.get_admin(), Some(t.admin.clone()));
    assert_eq!(t.client.get_pending_admin(), Some(new_admin.clone()));

    t.client.accept_admin();
    assert_eq!(t.last_auth(), new_admin);
    assert_eq!(t.client.get_admin(), Some(new_admin.clone()));
    assert_eq!(t.client.get_pending_admin(), None);

    // Admin-gated calls now need the new admin's signature.
    let bounty_id = t.create();
    let (_, claim_id) = t.claim(bounty_id);
    t.client.release(&new_admin, &bounty_id, &claim_id);
    assert_eq!(t.last_auth(), new_admin);
}

// --------------------------------------------------------- release_split

#[test]
fn test_release_split_50_50() {
    let t = setup();
    let bounty_id = t.create();
    let (claimant1, claim1) = t.claim(bounty_id);
    let (claimant2, claim2) = t.claim(bounty_id);

    let mut shares = soroban_sdk::Vec::new(&t.env);
    shares.push_back((claim1, 5_000));
    shares.push_back((claim2, 5_000));

    t.client.release_split(&t.admin, &bounty_id, &shares);
    assert_eq!(t.last_auth(), t.admin);

    // Each gets 200 (AMOUNT=400 / 2)
    assert_eq!(t.token.balance(&claimant1), 200);
    assert_eq!(t.token.balance(&claimant2), 200);
    assert_eq!(t.token.balance(&t.client.address), 0);

    let bounty = t.client.get_bounty(&bounty_id).unwrap();
    assert_eq!(bounty.status, BountyStatus::Released);
    assert_eq!(
        t.client.get_claim(&bounty_id, &claim1).unwrap().status,
        ClaimStatus::Accepted
    );
    assert_eq!(
        t.client.get_claim(&bounty_id, &claim2).unwrap().status,
        ClaimStatus::Accepted
    );
}

#[test]
fn test_release_split_rounding_remainder() {
    let t = setup();
    let bounty_id = t.create();
    let (claimant1, claim1) = t.claim(bounty_id);
    let (claimant2, claim2) = t.claim(bounty_id);
    let (claimant3, claim3) = t.claim(bounty_id);

    // 33.33% each, with 1 bps leftover = first gets remainder
    let mut shares = soroban_sdk::Vec::new(&t.env);
    shares.push_back((claim1, 3_333));
    shares.push_back((claim2, 3_333));
    shares.push_back((claim3, 3_334));

    t.client.release_split(&t.admin, &bounty_id, &shares);

    // AMOUNT = 400
    // claim1: first share, gets remainder = 400 - 133 - 133 = 134
    // claim2: (400 * 3333) / 10000 = 133
    // claim3: (400 * 3334) / 10000 = 133
    assert_eq!(t.token.balance(&claimant1), 134);
    assert_eq!(t.token.balance(&claimant2), 133);
    assert_eq!(t.token.balance(&claimant3), 133);
    assert_eq!(t.token.balance(&t.client.address), 0);
}

#[test]
fn test_release_split_rejects_invalid_sum() {
    let t = setup();
    let bounty_id = t.create();
    let (_, claim1) = t.claim(bounty_id);
    let (_, claim2) = t.claim(bounty_id);

    let mut shares = soroban_sdk::Vec::new(&t.env);
    shares.push_back((claim1, 5_000));
    shares.push_back((claim2, 4_000));

    assert_eq!(
        t.client.try_release_split(&t.admin, &bounty_id, &shares),
        Err(Ok(Error::InvalidShares))
    );

    // No funds moved
    assert_eq!(t.token.balance(&t.client.address), AMOUNT);
}

#[test]
fn test_release_split_rejects_duplicate_claim() {
    let t = setup();
    let bounty_id = t.create();
    let (_, claim1) = t.claim(bounty_id);

    let mut shares = soroban_sdk::Vec::new(&t.env);
    shares.push_back((claim1, 5_000));
    shares.push_back((claim1, 5_000));

    assert_eq!(
        t.client.try_release_split(&t.admin, &bounty_id, &shares),
        Err(Ok(Error::InvalidShares))
    );
}

#[test]
fn test_release_split_rejects_non_pending_claim() {
    let t = setup();
    let bounty_id = t.create();
    let (_, claim1) = t.claim(bounty_id);
    let (_, claim2) = t.claim(bounty_id);

    // Reject claim2 first
    t.client.reject_claim(&t.admin, &bounty_id, &claim2);

    let mut shares = soroban_sdk::Vec::new(&t.env);
    shares.push_back((claim1, 5_000));
    shares.push_back((claim2, 5_000));

    assert_eq!(
        t.client.try_release_split(&t.admin, &bounty_id, &shares),
        Err(Ok(Error::ClaimNotPending))
    );
}

#[test]
fn test_release_split_rejected_while_paused() {
    let t = setup();
    let bounty_id = t.create();
    let (_, claim1) = t.claim(bounty_id);
    let (_, claim2) = t.claim(bounty_id);

    let mut shares = soroban_sdk::Vec::new(&t.env);
    shares.push_back((claim1, 5_000));
    shares.push_back((claim2, 5_000));

    t.client.set_paused(&true);
    assert_eq!(
        t.client.try_release_split(&t.admin, &bounty_id, &shares),
        Err(Ok(Error::Paused))
    );
    assert_eq!(t.token.balance(&t.client.address), AMOUNT);
    assert_eq!(
        t.client.get_bounty(&bounty_id).unwrap().status,
        BountyStatus::Open
    );
}

#[test]
fn test_release_split_requires_approvals() {
    let t = setup();
    let bounty_id = t.create();
    let (_, claim1) = t.claim(bounty_id);
    let (_, claim2) = t.claim(bounty_id);

    let mut shares = soroban_sdk::Vec::new(&t.env);
    shares.push_back((claim1, 5_000));
    shares.push_back((claim2, 5_000));

    t.client.set_approvals_required(&2);
    assert_eq!(
        t.client.try_release_split(&t.admin, &bounty_id, &shares),
        Err(Ok(Error::ApprovalsRequired))
    );
    assert_eq!(t.token.balance(&t.client.address), AMOUNT);

    t.client.approve_claim(&t.admin, &bounty_id, &claim1);
    t.client.approve_claim(&t.admin, &bounty_id, &claim2);
    t.client.release_split(&t.admin, &bounty_id, &shares);
    assert_eq!(t.token.balance(&t.client.address), 0);
}

#[test]
fn test_release_split_pays_drips_share() {
    let t = setup();
    let drips_dest = Address::generate(&t.env);
    // 10% to Drips, 90% split between the two claimants.
    let bounty_id = t.create_with_drips(1_000, &drips_dest);
    let (claimant1, claim1) = t.claim(bounty_id);
    let (claimant2, claim2) = t.claim(bounty_id);

    let mut shares = soroban_sdk::Vec::new(&t.env);
    shares.push_back((claim1, 5_000));
    shares.push_back((claim2, 5_000));

    t.client.release_split(&t.admin, &bounty_id, &shares);

    // AMOUNT = 400 -> 40 to Drips, 360 split 50/50 = 180 each.
    let drips = t.token.balance(&drips_dest);
    let paid1 = t.token.balance(&claimant1);
    let paid2 = t.token.balance(&claimant2);
    assert_eq!(drips, 40);
    assert_eq!(paid1, 180);
    assert_eq!(paid2, 180);
    assert_eq!(drips + paid1 + paid2, AMOUNT);
    assert_eq!(t.token.balance(&t.client.address), 0);
}

#[test]
fn test_release_split_rejects_zero_bps_share() {
    let t = setup();
    let bounty_id = t.create();
    let (_, claim1) = t.claim(bounty_id);
    let (_, claim2) = t.claim(bounty_id);

    let mut shares = soroban_sdk::Vec::new(&t.env);
    shares.push_back((claim1, 10_000));
    shares.push_back((claim2, 0));

    assert_eq!(
        t.client.try_release_split(&t.admin, &bounty_id, &shares),
        Err(Ok(Error::InvalidShares))
    );
    assert_eq!(t.token.balance(&t.client.address), AMOUNT);
    assert_eq!(
        t.client.get_claim(&bounty_id, &claim2).unwrap().status,
        ClaimStatus::Pending
    );
}

// ------------------------------------------------- reviewer self-payout

#[test]
fn test_reviewer_cannot_release_own_claim() {
    let t = setup();
    let reviewer = Address::generate(&t.env);
    t.add_reviewer(&reviewer);
    let bounty_id = t.create();
    let claim_id = t
        .client
        .submit_claim(&bounty_id, &reviewer, &t.s("org/repo#123-pr-456"));

    assert_eq!(
        t.client.try_release(&reviewer, &bounty_id, &claim_id),
        Err(Ok(Error::ReviewerCannotBeClaimant))
    );
    assert_eq!(t.token.balance(&reviewer), 0);
    assert_eq!(t.token.balance(&t.client.address), AMOUNT);
}

#[test]
fn test_reviewer_cannot_release_split_own_claim() {
    let t = setup();
    let reviewer = Address::generate(&t.env);
    t.add_reviewer(&reviewer);
    let bounty_id = t.create();
    let own_claim = t
        .client
        .submit_claim(&bounty_id, &reviewer, &t.s("org/repo#123-pr-456"));
    let (_, other_claim) = t.claim(bounty_id);

    let mut shares = soroban_sdk::Vec::new(&t.env);
    shares.push_back((own_claim, 5_000));
    shares.push_back((other_claim, 5_000));

    assert_eq!(
        t.client.try_release_split(&reviewer, &bounty_id, &shares),
        Err(Ok(Error::ReviewerCannotBeClaimant))
    );
    assert_eq!(t.token.balance(&reviewer), 0);
    assert_eq!(t.token.balance(&t.client.address), AMOUNT);
}

#[test]
fn test_reviewer_cannot_approve_own_claim() {
    let t = setup();
    let reviewer = Address::generate(&t.env);
    t.add_reviewer(&reviewer);
    let bounty_id = t.create();
    let claim_id = t
        .client
        .submit_claim(&bounty_id, &reviewer, &t.s("org/repo#123-pr-456"));

    assert_eq!(
        t.client
            .try_approve_claim(&reviewer, &bounty_id, &claim_id),
        Err(Ok(Error::ReviewerCannotBeClaimant))
    );
    assert_eq!(t.token.balance(&reviewer), 0);
    assert_eq!(t.token.balance(&t.client.address), AMOUNT);
}

// --------------------------------------------------------- review window

#[test]
fn test_set_review_window_accepts_max() {
    let t = setup();
    t.client.set_review_window(&MAX_REVIEW_WINDOW_SECS);
    assert_eq!(t.last_auth(), t.admin);
    assert_eq!(
        t.client.get_config().review_window_secs,
        MAX_REVIEW_WINDOW_SECS
    );
}

#[test]
fn test_set_review_window_rejects_above_max() {
    let t = setup();
    assert_eq!(
        t.client
            .try_set_review_window(&(MAX_REVIEW_WINDOW_SECS + 1)),
        Err(Ok(Error::InvalidReviewWindow))
    );
    assert_eq!(t.client.get_config().review_window_secs, REVIEW_WINDOW_SECS);
}

// ------------------------------------------------- release_split properties

mod release_split_properties {
    use super::*;
    use proptest::prelude::*;

    /// Build a share list of `n` positive basis points summing to exactly
    /// 10_000, so `release_split` accepts it.
    fn split_bps(n: usize, mut raw: Vec<u32>) -> Vec<u32> {
        raw.truncate(n);
        while raw.len() < n {
            raw.push(1);
        }
        let mut bps: Vec<u32> = raw.into_iter().map(|v| v.max(1)).collect();
        let mut total: u32 = bps.iter().sum();
        // Normalize down to 10_000 while keeping every share >= 1.
        while total > 10_000 {
            let idx = bps
                .iter()
                .enumerate()
                .max_by_key(|(_, v)| **v)
                .map(|(i, _)| i)
                .unwrap();
            let excess = total - 10_000;
            let take = excess.min(bps[idx] - 1);
            bps[idx] -= take;
            total -= take;
        }
        // Hand any leftover to the first share.
        bps[0] += 10_000 - total;
        bps
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(1_000))]

        #[test]
        fn split_payouts_always_sum_to_bounty_amount(
            amount in 1i128..=1_000_000i128,
            n in 1usize..=8usize,
            raw in prop::collection::vec(1u32..=10_000u32, 8),
        ) {
            let bps = split_bps(n, raw);
            prop_assert_eq!(bps.iter().sum::<u32>(), 10_000);

            let t = setup();
            let bounty_id = t.client.create_bounty(
                &t.creator,
                &t.s("org/repo#123"),
                &Some(t.s("rust")),
                &Some(t.s("serde")),
                &Some(3),
                &amount,
                &t.token.address,
                &DEADLINE,
                &0,
                &None,
            );

            let mut claimants = Vec::new();
            let mut shares = soroban_sdk::Vec::new(&t.env);
            for bps_i in bps.iter() {
                let (claimant, claim_id) = t.claim(bounty_id);
                claimants.push(claimant);
                shares.push_back((claim_id, *bps_i));
            }

            t.client.release_split(&t.admin, &bounty_id, &shares);

            let mut paid: i128 = 0;
            for claimant in claimants.iter() {
                paid += t.token.balance(claimant);
            }
            prop_assert_eq!(paid, amount);
            prop_assert_eq!(t.token.balance(&t.client.address), 0);
        }
    }
}

// --------------------------------------------------------- drips share

#[test]
fn test_release_with_zero_drips_share_pays_claimant_in_full() {
    let t = setup();
    let drips_dest = Address::generate(&t.env);
    let bounty_id = t.create_with_drips(0, &drips_dest);
    let (claimant, claim_id) = t.claim(bounty_id);

    t.client.release(&t.admin, &bounty_id, &claim_id);
    assert_eq!(t.last_event_topic(), symbol_short!("released"));

    assert_eq!(t.token.balance(&claimant), AMOUNT);
    assert_eq!(t.token.balance(&drips_dest), 0);
    assert_eq!(t.token.balance(&t.client.address), 0);

    let bounty = t.client.get_bounty(&bounty_id).unwrap();
    assert_eq!(bounty.drips_share_bps, 0);
    assert_eq!(bounty.drips_destination, None);
}

#[test]
fn test_release_with_typical_drips_share_splits_payout() {
    let t = setup();
    let drips_dest = Address::generate(&t.env);
    // 10% to Drips, 90% to the claimant.
    let bounty_id = t.create_with_drips(1_000, &drips_dest);
    let (claimant, claim_id) = t.claim(bounty_id);

    t.client.release(&t.admin, &bounty_id, &claim_id);
    assert_eq!(t.last_event_topic(), symbol_short!("released"));

    // AMOUNT = 400 -> 40 to Drips, 360 to the claimant.
    assert_eq!(t.token.balance(&drips_dest), 40);
    assert_eq!(t.token.balance(&claimant), 360);
    assert_eq!(t.token.balance(&t.client.address), 0);

    let bounty = t.client.get_bounty(&bounty_id).unwrap();
    assert_eq!(bounty.status, BountyStatus::Released);
    assert_eq!(bounty.drips_share_bps, 1_000);
    assert_eq!(
        t.client.get_claim(&bounty_id, &claim_id).unwrap().status,
        ClaimStatus::Accepted
    );
}

#[test]
fn test_release_with_drips_share_rounds_down() {
    let t = setup();
    let drips_dest = Address::generate(&t.env);
    // 33.33% of 400 = 133.32 -> 133 to Drips, remainder to the claimant.
    let bounty_id = t.create_with_drips(3_333, &drips_dest);
    let (claimant, claim_id) = t.claim(bounty_id);

    t.client.release(&t.admin, &bounty_id, &claim_id);

    assert_eq!(t.token.balance(&drips_dest), 133);
    assert_eq!(t.token.balance(&claimant), 267);
    assert_eq!(t.token.balance(&t.client.address), 0);
}

#[test]
fn test_create_bounty_rejects_share_over_cap() {
    let t = setup();
    let drips_dest = Address::generate(&t.env);
    assert_eq!(
        t.client.try_create_bounty(
            &t.creator,
            &t.s("org/repo#123"),
            &None,
            &None,
            &None,
            &AMOUNT,
            &t.token.address,
            &DEADLINE,
            &(MAX_DRIPS_SHARE_BPS + 1),
            &Some(drips_dest),
        ),
        Err(Ok(Error::InvalidDripsShare))
    );
}

#[test]
fn test_create_bounty_with_drips_requires_destination() {
    let t = setup();
    assert_eq!(
        t.client.try_create_bounty(
            &t.creator,
            &t.s("org/repo#123"),
            &None,
            &None,
            &None,
            &AMOUNT,
            &t.token.address,
            &DEADLINE,
            &1_000,
            &None,
        ),
        Err(Ok(Error::InvalidDripsShare))
    );
    assert_eq!(t.client.bounty_count(), 0);
}

// ------------------------------------------------------------ fund_bounty

#[test]
fn test_fund_bounty_increases_amount() {
    let t = setup();
    let bounty_id = t.create();

    let funder2 = Address::generate(&t.env);
    StellarAssetClient::new(&t.env, &t.token.address).mint(&funder2, &500);

    t.client.fund_bounty(&funder2, &bounty_id, &100);
    assert_eq!(t.last_auth(), funder2);
    assert_eq!(t.last_event_topic(), symbol_short!("funded"));

    let bounty = t.client.get_bounty(&bounty_id).unwrap();
    assert_eq!(bounty.amount, AMOUNT + 100);
    assert_eq!(t.token.balance(&t.client.address), AMOUNT + 100);
    assert_eq!(t.token.balance(&funder2), 400);
}

#[test]
fn test_fund_bounty_tracks_multiple_funders() {
    let t = setup();
    let bounty_id = t.create();

    let funder2 = Address::generate(&t.env);
    let funder3 = Address::generate(&t.env);
    StellarAssetClient::new(&t.env, &t.token.address).mint(&funder2, &200);
    StellarAssetClient::new(&t.env, &t.token.address).mint(&funder3, &300);

    t.client.fund_bounty(&funder2, &bounty_id, &150);
    t.client.fund_bounty(&funder3, &bounty_id, &250);

    let bounty = t.client.get_bounty(&bounty_id).unwrap();
    assert_eq!(bounty.amount, AMOUNT + 150 + 250);
    assert_eq!(bounty.funders.len(), 3);
}

#[test]
fn test_cancel_bounty_refunds_all_funders_proportionally() {
    let t = setup();
    let bounty_id = t.create();

    let funder2 = Address::generate(&t.env);
    StellarAssetClient::new(&t.env, &t.token.address).mint(&funder2, &600);

    t.client.fund_bounty(&funder2, &bounty_id, &600);

    // Admin cancels
    t.client.cancel_bounty(&t.admin, &bounty_id);

    // Each funder gets back exactly what they put in
    assert_eq!(t.token.balance(&t.creator), 1_000 - AMOUNT + AMOUNT);
    assert_eq!(t.token.balance(&funder2), 600);
    assert_eq!(t.token.balance(&t.client.address), 0);
}

#[test]
fn test_fund_bounty_rejects_closed_bounty() {
    let t = setup();
    let bounty_id = t.create();
    let (_, claim_id) = t.claim(bounty_id);
    t.client.release(&t.admin, &bounty_id, &claim_id);

    let funder2 = Address::generate(&t.env);
    assert_eq!(
        t.client.try_fund_bounty(&funder2, &bounty_id, &100),
        Err(Ok(Error::BountyNotOpen))
    );
}

#[test]
fn test_fund_bounty_rejects_invalid_amount() {
    let t = setup();
    let bounty_id = t.create();
    let funder2 = Address::generate(&t.env);

    assert_eq!(
        t.client.try_fund_bounty(&funder2, &bounty_id, &0),
        Err(Ok(Error::InvalidAmount))
    );
    assert_eq!(
        t.client.try_fund_bounty(&funder2, &bounty_id, &-50),
        Err(Ok(Error::InvalidAmount))
    );
}

// --------------------------------------------------------- extend_deadline

#[test]
fn test_extend_deadline_works() {
    let t = setup();
    let bounty_id = t.create();

    let new_deadline = DEADLINE + 7 * 24 * 60 * 60;
    t.client
        .extend_deadline(&t.creator, &bounty_id, &new_deadline);
    assert_eq!(t.last_auth(), t.creator);
    assert_eq!(t.last_event_topic(), symbol_short!("extended"));

    let bounty = t.client.get_bounty(&bounty_id).unwrap();
    assert_eq!(bounty.deadline, new_deadline);
}

#[test]
fn test_extend_deadline_rejects_non_creator() {
    let t = setup();
    let bounty_id = t.create();
    let stranger = Address::generate(&t.env);

    assert_eq!(
        t.client
            .try_extend_deadline(&stranger, &bounty_id, &(DEADLINE + 1000)),
        Err(Ok(Error::NotAuthorized))
    );
}

#[test]
fn test_extend_deadline_rejects_earlier_deadline() {
    let t = setup();
    let bounty_id = t.create();

    assert_eq!(
        t.client
            .try_extend_deadline(&t.creator, &bounty_id, &(DEADLINE - 1)),
        Err(Ok(Error::InvalidDeadline))
    );
}

#[test]
fn test_extend_deadline_rejects_beyond_max_duration() {
    let t = setup();
    let bounty_id = t.create();

    let too_late = START + MAX_BOUNTY_DURATION_SECS + 1;
    assert_eq!(
        t.client
            .try_extend_deadline(&t.creator, &bounty_id, &too_late),
        Err(Ok(Error::InvalidDeadline))
    );
}

#[test]
fn test_extend_deadline_rejects_closed_bounty() {
    let t = setup();
    let bounty_id = t.create();
    let (_, claim_id) = t.claim(bounty_id);
    t.client.release(&t.admin, &bounty_id, &claim_id);

    assert_eq!(
        t.client
            .try_extend_deadline(&t.creator, &bounty_id, &(DEADLINE + 1000)),
        Err(Ok(Error::BountyNotOpen))
    );
}

#[test]
fn test_extend_deadline_checks_auth() {
    let t = setup();
    let bounty_id = t.create();
    let new_deadline = DEADLINE + 1000;

    t.client
        .extend_deadline(&t.creator, &bounty_id, &new_deadline);
    assert_eq!(t.last_auth(), t.creator);
}

// ---------------------------------------------------- token allowlist

#[test]
fn test_allow_token_works() {
    let t = setup_with_token_allowlist(false);

    assert!(!t.client.is_token_allowed(&t.token.address));

    t.client.allow_token(&t.token.address);
    assert_eq!(t.last_auth(), t.admin);
    assert_eq!(t.last_event_topic(), symbol_short!("tkn_allow"));

    assert!(t.client.is_token_allowed(&t.token.address));
}

#[test]
fn test_disallow_token_works() {
    let t = setup();
    t.client.allow_token(&t.token.address);
    assert!(t.client.is_token_allowed(&t.token.address));

    t.client.disallow_token(&t.token.address);
    assert_eq!(t.last_auth(), t.admin);
    assert_eq!(t.last_event_topic(), symbol_short!("tkn_deny"));

    assert!(!t.client.is_token_allowed(&t.token.address));
}

#[test]
fn test_create_bounty_rejects_disallowed_token() {
    let t = setup_with_token_allowlist(false);

    let result = t.client.try_create_bounty(
        &t.creator,
        &t.s("org/repo#1"),
        &None,
        &None,
        &None,
        &AMOUNT,
        &t.token.address,
        &DEADLINE,
        &0,
        &None,
    );
    assert_eq!(result, Err(Ok(Error::TokenNotAllowed)));
}

#[test]
fn test_create_bounty_works_with_allowed_token() {
    let t = setup();
    t.client.allow_token(&t.token.address);

    let bounty_id = t.create();
    assert_eq!(bounty_id, 1);
}

#[test]
fn test_non_admin_cannot_change_allowlist() {
    let t = setup();

    t.env.set_auths(&[]);
    assert!(t.client.try_allow_token(&t.token.address).is_err());
    assert!(t.client.try_disallow_token(&t.token.address).is_err());
}

// ------------------------------------------------------- min bounty amount

#[test]
fn test_min_amount_defaults_to_zero() {
    let t = setup();
    assert_eq!(t.client.get_min_amount(&t.token.address), 0);

    // Any positive amount is accepted while the minimum is 0.
    let bounty_id = t.client.create_bounty(
        &t.creator,
        &t.s("org/repo#1"),
        &None,
        &None,
        &None,
        &1,
        &t.token.address,
        &DEADLINE,
        &0,
        &None,
    );
    assert_eq!(bounty_id, 1);
}

#[test]
fn test_set_min_amount_requires_admin() {
    let t = setup();
    t.client.set_min_amount(&t.token.address, &100);
    assert_eq!(t.last_auth(), t.admin);
    assert_eq!(t.client.get_min_amount(&t.token.address), 100);

    t.env.set_auths(&[]);
    assert!(t.client.try_set_min_amount(&t.token.address, &200).is_err());
    assert_eq!(t.client.get_min_amount(&t.token.address), 100);
}

#[test]
fn test_create_bounty_enforces_min_amount() {
    let t = setup();
    t.client.set_min_amount(&t.token.address, &100);

    let create = |amount: i128| {
        t.client.try_create_bounty(
            &t.creator,
            &t.s("org/repo#1"),
            &None,
            &None,
            &None,
            &amount,
            &t.token.address,
            &DEADLINE,
            &0,
            &None,
        )
    };

    // Below the minimum.
    assert_eq!(create(99), Err(Ok(Error::AmountTooSmall)));
    // At the minimum.
    assert_eq!(create(100), Ok(Ok(1)));
    // Above the minimum.
    assert_eq!(create(101), Ok(Ok(2)));

    assert_eq!(t.client.bounty_count(), 2);
    assert_eq!(t.token.balance(&t.client.address), 100 + 101);
}

#[test]
fn test_min_amount_is_per_token() {
    let t = setup();
    let other_sac = t
        .env
        .register_stellar_asset_contract_v2(Address::generate(&t.env));
    let other = other_sac.address();
    t.client.allow_token(&other);
    t.client.set_min_amount(&t.token.address, &100);

    assert_eq!(t.client.get_min_amount(&other), 0);
    let bounty_id = t.client.create_bounty(
        &t.creator,
        &t.s("org/repo#1"),
        &None,
        &None,
        &None,
        &1,
        &other,
        &DEADLINE,
        &0,
        &None,
    );
    assert_eq!(bounty_id, 1);
}

// ---------------------------------------------------------------- get_config

#[test]
fn test_get_config_matches_constants() {
    let t = setup();
    let config = t.client.get_config();

    assert_eq!(config.review_window_secs, REVIEW_WINDOW_SECS);
    assert_eq!(config.max_claims_per_bounty, MAX_CLAIMS_PER_BOUNTY);
    assert_eq!(config.max_ref_len, MAX_REF_LEN);
    assert_eq!(config.max_bounty_duration_secs, MAX_BOUNTY_DURATION_SECS);
}

// ------------------------------------------------------------ bounty pool

#[test]
fn test_pool_receives_deposits_and_funds_bounties() {
    let t = setup();
    t.client.set_pool_address(&t.creator);
    t.client.deposit_to_pool(&t.creator, &t.token.address, &500);
    assert_eq!(t.client.get_pool_address(), Some(t.creator.clone()));
    assert_eq!(t.client.get_pool_balance(&t.token.address), 500);
    assert_eq!(t.token.balance(&t.client.address), 500);

    let issue = t.s("org/repo#1");
    let open = |amount| {
        t.client.try_create_bounty_from_pool(
            &issue,
            &None,
            &None,
            &None,
            &amount,
            &t.token.address,
            &DEADLINE,
        )
    };
    assert_eq!(open(501), Err(Ok(Error::InsufficientPoolBalance)));
    assert_eq!(open(0), Err(Ok(Error::InvalidAmount)));
    assert_eq!(open(-1), Err(Ok(Error::InvalidAmount)));
    assert_eq!(t.client.get_pool_balance(&t.token.address), 500);

    let bounty_id = open(200).unwrap().unwrap();
    let bounty = t.client.get_bounty(&bounty_id).unwrap();
    assert_eq!(bounty.creator, t.admin);
    assert_eq!(bounty.amount, 200);
    assert_eq!(bounty.token, t.token.address);
    assert_eq!(bounty.status, BountyStatus::Open);
    assert_eq!(t.client.get_pool_balance(&t.token.address), 300);
    assert_eq!(t.token.balance(&t.client.address), 500);

    t.env.set_auths(&[]);
    assert!(open(100).is_err());
    assert_eq!(t.client.get_pool_balance(&t.token.address), 300);
}

// ---- Resource budget regression -------------------------------------------
//
// Soroban caps every transaction at 100_000_000 CPU instructions and 40 MiB of
// memory on the network. These ceilings are those network limits, so a call
// that reaches them would fail on-chain. They are deliberately the hard limit,
// not a tight bound: the printed numbers show how much headroom each call has,
// and the ceilings can be lowered once the measured costs are known.
const CPU_CEILING: u64 = 100_000_000;
const MEM_CEILING: u64 = 40 * 1024 * 1024;

/// Prints the cost of the last invocation and asserts it is under the ceilings.
fn report_and_check_budget(env: &Env, call: &str) {
    let budget = env.cost_estimate().budget();
    let cpu = budget.cpu_instruction_cost();
    let mem = budget.memory_bytes_cost();
    println!("budget {call}: cpu_instructions={cpu} (ceiling {CPU_CEILING}), memory_bytes={mem} (ceiling {MEM_CEILING})");
    assert!(
        cpu < CPU_CEILING,
        "{call} used {cpu} CPU instructions, ceiling is {CPU_CEILING}"
    );
    assert!(
        mem < MEM_CEILING,
        "{call} used {mem} memory bytes, ceiling is {MEM_CEILING}"
    );
}

#[test]
fn test_resource_budget_for_bounty_lifecycle() {
    let t = setup();

    t.env.cost_estimate().budget().reset_default();
    let bounty_id = t.create();
    report_and_check_budget(&t.env, "create_bounty");

    t.env.cost_estimate().budget().reset_default();
    let (_claimant, claim_id) = t.claim(bounty_id);
    report_and_check_budget(&t.env, "submit_claim");

    t.env.cost_estimate().budget().reset_default();
    t.client.release(&t.admin, &bounty_id, &claim_id);
    report_and_check_budget(&t.env, "release");
}

#[test]
fn confirmed_report_proof_is_persisted_only_for_successful_bounties() {
    let t = setup();
    let proof = soroban_sdk::BytesN::from_array(&t.env, &[42; 32]);
    let id = t.client.create_bounty_with_proof(
        &t.creator,
        &t.s("public-advisory"),
        &proof,
        &AMOUNT,
        &t.token.address,
        &DEADLINE,
    );
    assert_eq!(t.client.bounty_proof(&id), Some(proof.clone()));
    assert_eq!(t.client.get_bounty(&id).unwrap().amount, AMOUNT);
    assert_eq!(
        t.client.try_create_bounty_with_proof(
            &t.creator,
            &t.s("public-advisory"),
            &proof,
            &0,
            &t.token.address,
            &DEADLINE,
        ),
        Err(Ok(Error::InvalidAmount)),
    );
    assert_eq!(t.client.bounty_proof(&(id + 1)), None);
}

// ------------------------------------------------- approvals (#615)

#[test]
fn test_removed_reviewer_approval_no_longer_counts() {
    let t = setup();
    let bounty_id = t.create();
    let (_, claim_id) = t.claim(bounty_id);

    let reviewer = Address::generate(&t.env);
    t.add_reviewer(&reviewer);
    t.client.approve_claim(&reviewer, &bounty_id, &claim_id);

    // The reviewer is removed after approving; their approval must stop
    // counting towards the required approvals.
    t.client.remove_reviewer(&reviewer);

    assert_eq!(
        t.client.try_release(&t.admin, &bounty_id, &claim_id),
        Err(Ok(Error::InsufficientApprovals))
    );
    assert_eq!(
        t.client.get_bounty(&bounty_id).unwrap().status,
        BountyStatus::Open
    );

    // A current reviewer's approval unblocks the release.
    let other = Address::generate(&t.env);
    t.add_reviewer(&other);
    t.client.approve_claim(&other, &bounty_id, &claim_id);
    t.client.release(&t.admin, &bounty_id, &claim_id);
    assert_eq!(
        t.client.get_bounty(&bounty_id).unwrap().status,
        BountyStatus::Released
    );
}

// ------------------------------------------------- missing checks (#617)

#[test]
fn test_fund_bounty_rejected_while_paused() {
    let t = setup();
    let bounty_id = t.create();
    let funder = Address::generate(&t.env);
    StellarAssetClient::new(&t.env, &t.token.address).mint(&funder, &500);

    t.client.set_paused(&true);
    assert_eq!(
        t.client.try_fund_bounty(&funder, &bounty_id, &100),
        Err(Ok(Error::Paused))
    );
    assert_eq!(t.client.get_bounty(&bounty_id).unwrap().amount, AMOUNT);
}

#[test]
fn test_deposit_to_pool_rejected_while_paused() {
    let t = setup();
    t.client.set_pool_address(&t.creator);

    t.client.set_paused(&true);
    assert_eq!(
        t.client
            .try_deposit_to_pool(&t.creator, &t.token.address, &100),
        Err(Ok(Error::Paused))
    );
    assert_eq!(t.client.get_pool_balance(&t.token.address), 0);
}

#[test]
fn test_fund_bounty_rejected_after_deadline() {
    let t = setup();
    let bounty_id = t.create();
    let funder = Address::generate(&t.env);
    StellarAssetClient::new(&t.env, &t.token.address).mint(&funder, &500);

    t.env.ledger().set_timestamp(DEADLINE);
    assert_eq!(
        t.client.try_fund_bounty(&funder, &bounty_id, &100),
        Err(Ok(Error::ClaimWindowClosed))
    );
    assert_eq!(t.client.get_bounty(&bounty_id).unwrap().amount, AMOUNT);
}

#[test]
fn test_deposit_to_pool_rejects_disallowed_token() {
    let t = setup_with_token_allowlist(false);
    t.client.set_pool_address(&t.creator);

    assert_eq!(
        t.client
            .try_deposit_to_pool(&t.creator, &t.token.address, &100),
        Err(Ok(Error::TokenNotAllowed))
    );
    assert_eq!(t.client.get_pool_balance(&t.token.address), 0);
}

#[test]
fn test_fund_bounty_caps_number_of_funders() {
    let t = setup();
    let bounty_id = t.create();

    // The creator already counts as the first funder.
    for _ in 1..MAX_FUNDERS_PER_BOUNTY {
        let funder = Address::generate(&t.env);
        StellarAssetClient::new(&t.env, &t.token.address).mint(&funder, &100);
        t.client.fund_bounty(&funder, &bounty_id, &10);
    }
    assert_eq!(
        t.client.get_bounty(&bounty_id).unwrap().funders.len(),
        MAX_FUNDERS_PER_BOUNTY
    );

    let one_more = Address::generate(&t.env);
    StellarAssetClient::new(&t.env, &t.token.address).mint(&one_more, &100);
    assert_eq!(
        t.client.try_fund_bounty(&one_more, &bounty_id, &10),
        Err(Ok(Error::TooManyFunders))
    );
}

// ------------------------------------------- re-claim after withdraw (#619)

#[test]
fn test_claimant_can_reclaim_after_withdraw() {
    let t = setup();
    let bounty_id = t.create();
    let (claimant, first) = t.claim(bounty_id);

    t.client.withdraw_claim(&claimant, &bounty_id, &first);
    assert_eq!(
        t.client.get_claim(&bounty_id, &first).unwrap().status,
        ClaimStatus::Withdrawn
    );

    let second = t
        .client
        .submit_claim(&bounty_id, &claimant, &t.s("org/repo#123-pr-789"));
    assert_ne!(second, first);
    assert_eq!(
        t.client.get_claim(&bounty_id, &second).unwrap().status,
        ClaimStatus::Pending
    );
    assert_eq!(t.client.get_claim_id(&bounty_id, &claimant), Some(second));
}

#[test]
fn test_duplicate_claim_still_rejected_for_pending_status() {
    let t = setup();
    let bounty_id = t.create();
    let (claimant, _) = t.claim(bounty_id);

    assert_eq!(
        t.client
            .try_submit_claim(&bounty_id, &claimant, &t.s("again")),
        Err(Ok(Error::DuplicateClaim))
    );
}

#[test]
fn test_submit_withdraw_cycles_still_hit_claim_cap() {
    let t = setup();
    let bounty_id = t.create();
    let claimant = Address::generate(&t.env);

    for _ in 0..MAX_CLAIMS_PER_BOUNTY {
        let claim_id = t
            .client
            .submit_claim(&bounty_id, &claimant, &t.s("org/repo#123-pr-456"));
        t.client.withdraw_claim(&claimant, &bounty_id, &claim_id);
    }

    assert_eq!(
        t.client
            .try_submit_claim(&bounty_id, &claimant, &t.s("org/repo#123-pr-456")),
        Err(Ok(Error::TooManyClaims))
    );
}
