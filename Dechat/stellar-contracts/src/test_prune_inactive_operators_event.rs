//! Tests for `OperatorPrunedEvent` and for how pruning interacts with the
//! operator cap enforced by `set_operator`.
//!
//! `set_operator` prunes inactive operators *before* checking the cap, so a
//! stale operator frees a slot for a new one.

extern crate std;

use crate::{Error, FiatBridge, FiatBridgeClient, EVENT_VERSION};
use soroban_sdk::{
    testutils::{Address as _, Events as _, Ledger as _},
    token,
    xdr::{ContractEventBody, ScSymbol, ScVal, StringM},
    Address, Env, Vec,
};

fn setup_bridge<'a>(env: &Env) -> (Address, FiatBridgeClient<'a>) {
    let admin = Address::generate(env);
    let token_address = env
        .register_stellar_asset_contract_v2(admin.clone())
        .address();
    let _ = token::Client::new(env, &token_address);

    let contract_id = env.register(FiatBridge, ());
    let client = FiatBridgeClient::new(env, &contract_id);

    let mut signers = Vec::new(env);
    signers.push_back(admin.clone());
    client.init(&admin, &token_address, &1_000_000, &100, &signers, &1, &0);

    (contract_id, client)
}

/// Data maps of every bridge event emitted by the most recent invocation.
fn event_maps(env: &Env, contract_id: &Address) -> std::vec::Vec<std::vec::Vec<(ScVal, ScVal)>> {
    env.events()
        .all()
        .filter_by_contract(contract_id)
        .events()
        .iter()
        .filter_map(|e| {
            let ContractEventBody::V0(body) = &e.body;
            match &body.data {
                ScVal::Map(Some(map)) => {
                    Some(map.iter().map(|m| (m.key.clone(), m.val.clone())).collect())
                }
                _ => None,
            }
        })
        .collect()
}

fn field(map: &[(ScVal, ScVal)], name: &str) -> Option<ScVal> {
    let key = ScVal::Symbol(ScSymbol(StringM::try_from(name).ok()?));
    map.iter().find(|(k, _)| *k == key).map(|(_, v)| v.clone())
}

/// Maps that look like an `OperatorPrunedEvent` (`operator` + `ledger`, and no
/// `active` field, which distinguishes it from `SetOperatorEvent`).
fn pruned_events(env: &Env, contract_id: &Address) -> std::vec::Vec<std::vec::Vec<(ScVal, ScVal)>> {
    event_maps(env, contract_id)
        .into_iter()
        .filter(|m| field(m, "operator").is_some() && field(m, "active").is_none())
        .filter(|m| field(m, "ledger").is_some() && field(m, "nonce").is_none())
        .collect()
}

fn go_stale(env: &Env, bridge: &FiatBridgeClient) {
    let threshold = bridge.get_inactivity_threshold();
    env.ledger()
        .with_mut(|li| li.sequence_number += threshold + 1);
}

/// At the cap, a stale operator is pruned first, which frees the slot for a
/// new operator. The prune emits `OperatorPrunedEvent` for the stale one.
#[test]
fn stale_operator_frees_slot_at_cap_and_emits_pruned_event() {
    let env = Env::default();
    env.mock_all_auths();
    let (contract_id, bridge) = setup_bridge(&env);

    let stale = Address::generate(&env);
    let fresh = Address::generate(&env);
    bridge.set_operator(&stale, &true, &0);
    bridge.set_operator(&fresh, &true, &1);
    bridge.set_max_operators(&2);

    // Cap is full: a third operator is refused.
    let blocked = Address::generate(&env);
    assert_eq!(
        bridge.try_set_operator(&blocked, &true, &2),
        Err(Ok(Error::OperatorCapReached))
    );

    // Only `fresh` stays live; `stale` passes InactivityThreshold.
    let threshold = bridge.get_inactivity_threshold();
    env.ledger().with_mut(|li| li.sequence_number += threshold);
    bridge.heartbeat(&fresh, &1);
    env.ledger().with_mut(|li| li.sequence_number += 1);

    let newcomer = Address::generate(&env);
    bridge.set_operator(&newcomer, &true, &2);

    // Read events first: later calls replace the event buffer.
    let pruned = pruned_events(&env, &contract_id);
    let ledger = env.ledger().sequence();

    assert!(bridge.is_operator(&newcomer));
    assert!(bridge.is_operator(&fresh));
    assert!(!bridge.is_operator(&stale));

    assert_eq!(pruned.len(), 1);
    assert_eq!(
        field(&pruned[0], "version"),
        Some(ScVal::U32(EVENT_VERSION))
    );
    assert_eq!(field(&pruned[0], "ledger"), Some(ScVal::U32(ledger)));
}

/// When nobody is stale the cap still refuses a new operator and nothing is
/// pruned.
#[test]
fn cap_still_enforced_when_no_operator_is_stale() {
    let env = Env::default();
    env.mock_all_auths();
    let (contract_id, bridge) = setup_bridge(&env);

    bridge.set_operator(&Address::generate(&env), &true, &0);
    bridge.set_max_operators(&1);

    assert_eq!(
        bridge.try_set_operator(&Address::generate(&env), &true, &1),
        Err(Ok(Error::OperatorCapReached))
    );
    assert_eq!(pruned_events(&env, &contract_id).len(), 0);
}

/// Every stale operator gets its own pruned event.
#[test]
fn each_stale_operator_emits_one_pruned_event() {
    let env = Env::default();
    env.mock_all_auths();
    let (contract_id, bridge) = setup_bridge(&env);

    bridge.set_operator(&Address::generate(&env), &true, &0);
    bridge.set_operator(&Address::generate(&env), &true, &1);
    bridge.set_operator(&Address::generate(&env), &true, &2);

    go_stale(&env, &bridge);
    bridge.prune_inactive_operators();

    assert_eq!(pruned_events(&env, &contract_id).len(), 3);
}
