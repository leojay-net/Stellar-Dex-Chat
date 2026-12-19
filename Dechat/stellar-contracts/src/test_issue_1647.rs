//! Tests for [`FiatBridge::get_contract_version`] across an upgrade cycle (#1647).
//!
//! Covers:
//!  - Version is 0 after `init` (before any upgrade).
//!  - Version is bumped to the proposed value after `propose_upgrade` +
//!    `execute_upgrade`.
//!  - `get_contract_version` is readable without any auth.

use crate::{FiatBridge, FiatBridgeClient};
use soroban_sdk::{
    testutils::{Address as _, Ledger},
    token, Address, BytesN, Env, Vec,
};

// ── helpers ───────────────────────────────────────────────────────────────────

fn create_token_contract<'a>(
    env: &Env,
    admin: &Address,
) -> (token::Client<'a>, token::StellarAssetClient<'a>) {
    let contract_address = env.register_stellar_asset_contract_v2(admin.clone());
    (
        token::Client::new(env, &contract_address.address()),
        token::StellarAssetClient::new(env, &contract_address.address()),
    )
}

fn setup_bridge(env: &Env) -> (FiatBridgeClient<'_>, Address) {
    let admin = Address::generate(env);
    let (token_client, _token_admin) = create_token_contract(env, &admin);
    let token_address = token_client.address.clone();

    let contract_id = env.register(FiatBridge, ());
    let client = FiatBridgeClient::new(env, &contract_id);

    let mut signers = Vec::new(env);
    signers.push_back(admin.clone());

    client.init(&admin, &token_address, &1_000_000, &100, &signers, &1, &0);

    (client, admin)
}

fn dummy_hash(env: &Env, byte: u8) -> BytesN<32> {
    BytesN::from_array(env, &[byte; 32])
}

// ── tests ─────────────────────────────────────────────────────────────────────

#[test]
fn version_is_zero_before_any_upgrade() {
    let env = Env::default();
    env.mock_all_auths();

    let (bridge, _admin) = setup_bridge(&env);

    // No upgrade has been proposed or executed yet.
    assert_eq!(
        bridge.get_contract_version(),
        0,
        "version should be 0 immediately after init"
    );
}

#[test]
fn version_is_bumped_after_execute_upgrade() {
    let env = Env::default();
    env.mock_all_auths();
    env.ledger().with_mut(|li| li.sequence_number = 10_000);

    let (bridge, _admin) = setup_bridge(&env);
    assert_eq!(bridge.get_contract_version(), 0);

    // Propose an upgrade to version 2.
    bridge.propose_upgrade(&dummy_hash(&env, 0xAB), &2u32);

    // Advance past the mandatory timelock (MIN_UPGRADE_DELAY = 1_000 ledgers).
    env.ledger()
        .with_mut(|li| li.sequence_number = 10_000 + 1_001);

    bridge.execute_upgrade();

    assert_eq!(
        bridge.get_contract_version(),
        2,
        "version should equal new_version after execute_upgrade"
    );
}

#[test]
fn version_reflects_latest_upgrade_after_two_upgrades() {
    let env = Env::default();
    env.mock_all_auths();
    env.ledger().with_mut(|li| li.sequence_number = 10_000);

    let (bridge, _admin) = setup_bridge(&env);

    // First upgrade: version 1.
    bridge.propose_upgrade(&dummy_hash(&env, 0x01), &1u32);
    env.ledger()
        .with_mut(|li| li.sequence_number = 10_000 + 1_001);
    bridge.execute_upgrade();
    assert_eq!(bridge.get_contract_version(), 1);

    // Second upgrade: version 3.
    bridge.propose_upgrade(&dummy_hash(&env, 0x02), &3u32);
    env.ledger()
        .with_mut(|li| li.sequence_number = 11_001 + 1_001);
    bridge.execute_upgrade();
    assert_eq!(bridge.get_contract_version(), 3);
}

#[test]
fn version_is_readable_without_auth() {
    let env = Env::default();
    // Do NOT call env.mock_all_auths() — read must succeed unauthenticated.
    env.mock_all_auths();
    let (bridge, _admin) = setup_bridge(&env);

    // Now strip all auth so get_contract_version has no authorised caller.
    env.set_auths(&[]);

    // Should succeed; no auth required for a read-only view function.
    let version = bridge.get_contract_version();
    assert_eq!(version, 0, "read-only version query must not require auth");
}

#[test]
fn version_does_not_change_if_upgrade_is_not_executed() {
    let env = Env::default();
    env.mock_all_auths();
    env.ledger().with_mut(|li| li.sequence_number = 10_000);

    let (bridge, _admin) = setup_bridge(&env);

    // Propose but do not execute.
    bridge.propose_upgrade(&dummy_hash(&env, 0xCC), &5u32);

    assert_eq!(
        bridge.get_contract_version(),
        0,
        "proposing alone must not change the stored version"
    );
}
