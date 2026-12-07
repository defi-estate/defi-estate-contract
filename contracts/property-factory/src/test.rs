extern crate std;

use super::*;
use soroban_sdk::testutils::Address as _;

// The factory deploys the real child contracts, so the tests need their
// optimized builds: run `cargo build --target wasm32v1-none --release` first.
mod property_token {
    soroban_sdk::contractimport!(file = "../../target/wasm32v1-none/release/property_token.wasm");
}

mod yield_distributor {
    soroban_sdk::contractimport!(
        file = "../../target/wasm32v1-none/release/yield_distributor.wasm"
    );
}

const CLAIM_WINDOW_SECS: u64 = 86_400;

fn err(e: Error) -> soroban_sdk::Error {
    soroban_sdk::Error::from_contract_error(e as u32)
}

struct Setup<'a> {
    env: Env,
    admin: Address,
    payout_token: Address,
    client: PropertyFactoryClient<'a>,
}

fn setup() -> Setup<'static> {
    let env = Env::default();
    env.mock_all_auths();
    let admin = Address::generate(&env);
    let token_hash = env.deployer().upload_contract_wasm(property_token::WASM);
    let distributor_hash = env.deployer().upload_contract_wasm(yield_distributor::WASM);
    let id = env.register(PropertyFactory, (admin.clone(), token_hash, distributor_hash));
    let payout_token = env
        .register_stellar_asset_contract_v2(admin.clone())
        .address();
    Setup {
        client: PropertyFactoryClient::new(&env, &id),
        env,
        admin,
        payout_token,
    }
}

fn create(s: &Setup, property_id: &str) -> (Address, Address) {
    s.client.create_property(
        &String::from_str(&s.env, property_id),
        &String::from_str(&s.env, "Lekki Garden Shares"),
        &String::from_str(&s.env, "LKGS"),
        &10_000,
        &s.payout_token,
        &CLAIM_WINDOW_SECS,
    )
}

#[test]
fn constructor_stores_admin_and_hashes() {
    let s = setup();
    assert_eq!(s.client.admin(), s.admin);
    assert_eq!(s.client.property_count(), 0);
    assert_eq!(s.client.pending_admin(), None);
    assert_eq!(s.client.version(), VERSION);
}

#[test]
fn create_property_deploys_and_wires_children() {
    let s = setup();
    let (token, distributor) = create(&s, "prop-001");
    assert_ne!(token, distributor);

    let token_client = property_token::Client::new(&s.env, &token);
    assert_eq!(token_client.admin(), s.admin);
    assert_eq!(
        token_client.property_id(),
        String::from_str(&s.env, "prop-001")
    );
    assert_eq!(token_client.symbol(), String::from_str(&s.env, "LKGS"));
    assert_eq!(token_client.max_supply(), 10_000);

    let distributor_client = yield_distributor::Client::new(&s.env, &distributor);
    assert_eq!(distributor_client.admin(), s.admin);
    assert_eq!(distributor_client.share_token(), token);
    assert_eq!(distributor_client.payout_token(), s.payout_token);
    assert_eq!(distributor_client.claim_window_secs(), CLAIM_WINDOW_SECS);
}

#[test]
fn create_property_registers_entry() {
    let s = setup();
    let (token, distributor) = create(&s, "prop-001");
    let entry = s
        .client
        .get_property(&String::from_str(&s.env, "prop-001"))
        .unwrap();
    assert_eq!(entry.token, token);
    assert_eq!(entry.distributor, distributor);
    assert_eq!(entry.max_supply, 10_000);
    assert_eq!(entry.payout_token, s.payout_token);
    assert_eq!(s.client.property_count(), 1);
}

#[test]
fn unknown_property_is_none() {
    let s = setup();
    assert_eq!(
        s.client.get_property(&String::from_str(&s.env, "missing")),
        None
    );
}

#[test]
fn create_property_twice_fails() {
    let s = setup();
    create(&s, "prop-001");
    assert_eq!(
        s.client.try_create_property(
            &String::from_str(&s.env, "prop-001"),
            &String::from_str(&s.env, "Other"),
            &String::from_str(&s.env, "OTH"),
            &5,
            &s.payout_token,
            &CLAIM_WINDOW_SECS,
        ),
        Err(Ok(err(Error::PropertyExists)))
    );
    assert_eq!(s.client.property_count(), 1);
}

#[test]
fn create_property_rejects_non_positive_supply() {
    let s = setup();
    for supply in [0i128, -1] {
        assert_eq!(
            s.client.try_create_property(
                &String::from_str(&s.env, "prop-001"),
                &String::from_str(&s.env, "Shares"),
                &String::from_str(&s.env, "SHR"),
                &supply,
                &s.payout_token,
                &CLAIM_WINDOW_SECS,
            ),
            Err(Ok(err(Error::InvalidAmount)))
        );
    }
}

#[test]
fn create_property_rejects_empty_metadata() {
    let s = setup();
    let empty = String::from_str(&s.env, "");
    let filled = String::from_str(&s.env, "x");
    for (id, name, symbol) in [
        (&empty, &filled, &filled),
        (&filled, &empty, &filled),
        (&filled, &filled, &empty),
    ] {
        assert_eq!(
            s.client.try_create_property(
                id,
                name,
                symbol,
                &1,
                &s.payout_token,
                &CLAIM_WINDOW_SECS
            ),
            Err(Ok(err(Error::InvalidMetadata)))
        );
    }
}

#[test]
#[should_panic]
fn create_property_requires_admin_auth() {
    let s = setup();
    s.env.mock_auths(&[]);
    create(&s, "prop-001");
}

#[test]
fn list_properties_paginates_in_creation_order() {
    let s = setup();
    let ids = ["a", "b", "c"];
    for id in ids {
        create(&s, id);
    }
    let page = s.client.list_properties(&1, &5);
    assert_eq!(page.len(), 2);
    assert_eq!(
        page.get(0).unwrap().property_id,
        String::from_str(&s.env, "b")
    );
    assert_eq!(
        page.get(1).unwrap().property_id,
        String::from_str(&s.env, "c")
    );
    assert_eq!(s.client.list_properties(&0, &0).len(), 0);
    assert_eq!(s.client.list_properties(&3, &5).len(), 0);
    assert_eq!(s.client.list_properties(&u32::MAX, &5).len(), 0);
}

#[test]
fn list_properties_rejects_oversized_limit() {
    let s = setup();
    assert_eq!(
        s.client.try_list_properties(&0, &(MAX_PAGE_SIZE + 1)),
        Err(Ok(err(Error::InvalidLimit)))
    );
}

#[test]
fn distinct_properties_get_distinct_addresses() {
    let s = setup();
    let (t1, d1) = create(&s, "prop-001");
    let (t2, d2) = create(&s, "prop-002");
    assert_ne!(t1, t2);
    assert_ne!(d1, d2);
}

#[test]
fn set_wasm_hashes_updates_views() {
    let s = setup();
    let token_hash = BytesN::from_array(&s.env, &[1u8; 32]);
    let distributor_hash = BytesN::from_array(&s.env, &[2u8; 32]);
    s.client.set_wasm_hashes(&token_hash, &distributor_hash);
    assert_eq!(s.client.token_wasm_hash(), token_hash);
    assert_eq!(s.client.distributor_wasm_hash(), distributor_hash);
}

#[test]
#[should_panic]
fn set_wasm_hashes_requires_admin_auth() {
    let s = setup();
    s.env.mock_auths(&[]);
    let hash = BytesN::from_array(&s.env, &[1u8; 32]);
    s.client.set_wasm_hashes(&hash, &hash);
}

#[test]
fn propose_and_accept_admin() {
    let s = setup();
    let new_admin = Address::generate(&s.env);
    s.client.propose_admin(&new_admin);
    assert_eq!(s.client.admin(), s.admin);
    assert_eq!(s.client.pending_admin(), Some(new_admin.clone()));
    s.client.accept_admin();
    assert_eq!(s.client.admin(), new_admin);
    assert_eq!(s.client.pending_admin(), None);
}

#[test]
fn accept_admin_without_proposal_fails() {
    let s = setup();
    assert_eq!(
        s.client.try_accept_admin(),
        Err(Ok(err(Error::NoPendingAdmin)))
    );
}

#[test]
fn accept_admin_requires_pending_admin_auth() {
    let s = setup();
    s.client.propose_admin(&Address::generate(&s.env));
    s.env.mock_auths(&[]);
    assert!(s.client.try_accept_admin().is_err());
    assert_eq!(s.client.admin(), s.admin);
}

#[test]
fn cancel_admin_proposal_clears_pending() {
    let s = setup();
    s.client.propose_admin(&Address::generate(&s.env));
    s.client.cancel_admin_proposal();
    assert_eq!(s.client.pending_admin(), None);
    assert_eq!(
        s.client.try_accept_admin(),
        Err(Ok(err(Error::NoPendingAdmin)))
    );
}

#[test]
#[should_panic]
fn upgrade_requires_admin_auth() {
    let s = setup();
    s.env.mock_auths(&[]);
    s.client
        .upgrade(&BytesN::from_array(&s.env, &[0u8; 32]));
}
