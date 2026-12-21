//! Tests for Issues #1680 (registered token enumeration), #1681 (granular
//! pause flags), #1682 (old/new values in admin setter events) and #1683
//! (per-user pending withdrawal cap).

use crate::{Error, FiatBridge, FiatBridgeClient, EVENT_VERSION, MAX_REGISTERED_TOKENS};
use soroban_sdk::{
    testutils::{Address as _, Events as _, Ledger as _},
    token::StellarAssetClient,
    vec,
    xdr::{ContractEventBody, ScSymbol, ScVal, StringM},
    Address, Bytes, Env,
};

struct Ctx<'a> {
    env: Env,
    id: Address,
    bridge: FiatBridgeClient<'a>,
    token: Address,
    sac: StellarAssetClient<'a>,
}

fn setup<'a>() -> Ctx<'a> {
    let env = Env::default();
    env.mock_all_auths();
    let admin = Address::generate(&env);
    let token = env
        .register_stellar_asset_contract_v2(Address::generate(&env))
        .address();
    let sac = StellarAssetClient::new(&env, &token);
    let id = env.register(FiatBridge, ());
    let bridge = FiatBridgeClient::new(&env, &id);
    bridge.init(
        &admin,
        &token,
        &1_000_000,
        &1,
        &vec![&env, admin.clone()],
        &1,
        &0,
    );
    Ctx {
        env,
        id,
        bridge,
        token,
        sac,
    }
}

fn deposit(c: &Ctx, user: &Address, amount: i128) -> Result<(), Error> {
    c.sac.mint(user, &amount);
    match c
        .bridge
        .try_deposit(user, &amount, &c.token, &Bytes::new(&c.env), &0, &0, &None)
    {
        Ok(_) => Ok(()),
        Err(Ok(e)) => Err(e),
        Err(Err(_)) => panic!("unexpected host error"),
    }
}

fn sym(s: &str) -> ScVal {
    ScVal::Symbol(ScSymbol(StringM::try_from(s).unwrap()))
}

/// Returns `field` of the most recent event whose topic is `topic`.
fn last_event_field(c: &Ctx, topic: &str, field: &str) -> Option<ScVal> {
    let events = c.env.events().all().filter_by_contract(&c.id);
    let mut out = None;
    for e in events.events().iter() {
        let ContractEventBody::V0(body) = &e.body;
        if !body.topics.iter().any(|t| t == &sym(topic)) {
            continue;
        }
        if let ScVal::Map(Some(map)) = &body.data {
            out = map
                .iter()
                .find(|m| m.key == sym(field))
                .map(|m| m.val.clone());
        }
    }
    out
}

fn i128v(v: i128) -> ScVal {
    v.into()
}

// ── #1680 ─────────────────────────────────────────────────────────────────

#[test]
fn registered_tokens_empty_before_any_registration() {
    let c = setup();
    assert_eq!(c.bridge.get_registered_tokens_count(), 0);
    assert_eq!(c.bridge.get_registered_tokens(&0, &10).len(), 0);
}

#[test]
fn registered_tokens_are_listed_in_order_with_pagination() {
    let c = setup();
    let toks: [Address; 5] = core::array::from_fn(|_| Address::generate(&c.env));
    for t in toks.iter() {
        c.bridge.register_token(t, &1_000, &0);
    }
    assert_eq!(c.bridge.get_registered_tokens_count(), 5);

    let all = c.bridge.get_registered_tokens(&0, &100);
    assert_eq!(all.len(), 5);
    for (i, t) in toks.iter().enumerate() {
        assert_eq!(all.get(i as u32).unwrap(), *t);
    }

    let page = c.bridge.get_registered_tokens(&2, &2);
    assert_eq!(page.len(), 2);
    assert_eq!(page.get(0).unwrap(), toks[2]);
    assert_eq!(page.get(1).unwrap(), toks[3]);

    assert_eq!(c.bridge.get_registered_tokens(&4, &10).len(), 1);
    assert_eq!(c.bridge.get_registered_tokens(&5, &10).len(), 0);
    assert_eq!(c.bridge.get_registered_tokens(&99, &10).len(), 0);
    assert_eq!(c.bridge.get_registered_tokens(&0, &0).len(), 0);
    assert_eq!(
        c.bridge.get_registered_tokens(&u32::MAX, &u32::MAX).len(),
        0
    );
}

#[test]
fn rejected_registration_is_not_listed() {
    let c = setup();
    let t = Address::generate(&c.env);
    c.bridge.register_token(&t, &1_000, &0);
    assert_eq!(
        c.bridge.try_register_token(&t, &1_000, &0),
        Err(Ok(Error::TokenAlreadyRegistered))
    );
    assert_eq!(
        c.bridge
            .try_register_token(&Address::generate(&c.env), &0, &0),
        Err(Ok(Error::ZeroAmount))
    );
    assert_eq!(c.bridge.get_registered_tokens_count(), 1);
}

#[test]
fn registry_is_bounded() {
    let c = setup();
    for _ in 0..MAX_REGISTERED_TOKENS {
        c.bridge
            .register_token(&Address::generate(&c.env), &1_000, &0);
    }
    assert_eq!(
        c.bridge
            .try_register_token(&Address::generate(&c.env), &1_000, &0),
        Err(Ok(Error::TokenRegistryFull))
    );
    assert_eq!(
        c.bridge.get_registered_tokens_count(),
        MAX_REGISTERED_TOKENS
    );
}

// ── #1681 ─────────────────────────────────────────────────────────────────

#[test]
fn pause_deposits_blocks_deposits_but_not_withdrawals() {
    let c = setup();
    let user = Address::generate(&c.env);
    deposit(&c, &user, 1_000).unwrap();
    c.bridge.pause_deposits();
    assert!(c.bridge.are_deposits_paused());
    assert!(!c.bridge.are_withdrawals_paused());
    assert_eq!(deposit(&c, &user, 10), Err(Error::ContractPaused));
    // withdrawals still flow
    let id = c
        .bridge
        .request_withdrawal(&user, &100, &c.token, &None, &0);
    c.bridge.cancel_withdrawal(&id);
    c.bridge.unpause_deposits();
    assert!(!c.bridge.are_deposits_paused());
    deposit(&c, &user, 10).unwrap();
}

#[test]
fn pause_withdrawals_blocks_withdrawals_but_not_deposits() {
    let c = setup();
    let user = Address::generate(&c.env);
    deposit(&c, &user, 1_000).unwrap();
    let id = c
        .bridge
        .request_withdrawal(&user, &100, &c.token, &None, &0);
    c.bridge.pause_withdrawals();
    assert!(c.bridge.are_withdrawals_paused());
    assert!(!c.bridge.are_deposits_paused());
    deposit(&c, &user, 10).unwrap();
    assert_eq!(
        c.bridge
            .try_request_withdrawal(&user, &1, &c.token, &None, &0),
        Err(Ok(Error::ContractPaused))
    );
    assert_eq!(
        c.bridge.try_cancel_withdrawal(&id),
        Err(Ok(Error::ContractPaused))
    );
    assert_eq!(
        c.bridge.try_reclaim_expired_withdrawal(&id),
        Err(Ok(Error::ContractPaused))
    );
    let nonce = c.bridge.get_withdrawal_execution_nonce(&user);
    assert_eq!(
        c.bridge.try_execute_withdrawal(&id, &None, &0, &0, &nonce),
        Err(Ok(Error::ContractPaused))
    );
    assert_eq!(
        c.bridge
            .try_withdraw(&c.bridge.get_admin(), &user, &1, &c.token),
        Err(Ok(Error::ContractPaused))
    );
    c.bridge.unpause_withdrawals();
    c.bridge.cancel_withdrawal(&id);
}

#[test]
fn global_pause_blocks_both_and_overrides_granular_unpause() {
    let c = setup();
    let user = Address::generate(&c.env);
    deposit(&c, &user, 1_000).unwrap();
    c.bridge.pause();
    assert!(c.bridge.are_deposits_paused());
    assert!(c.bridge.are_withdrawals_paused());
    assert_eq!(deposit(&c, &user, 10), Err(Error::ContractPaused));
    assert_eq!(
        c.bridge
            .try_request_withdrawal(&user, &1, &c.token, &None, &0),
        Err(Ok(Error::ContractPaused))
    );
    // Clearing a granular flag does not lift the global pause.
    c.bridge.unpause_deposits();
    c.bridge.unpause_withdrawals();
    assert!(c.bridge.are_deposits_paused());
    assert!(c.bridge.are_withdrawals_paused());
    c.bridge.unpause();
    assert!(!c.bridge.are_deposits_paused());
    assert!(!c.bridge.are_withdrawals_paused());
}

#[test]
fn global_unpause_does_not_clear_granular_flags() {
    let c = setup();
    c.bridge.pause_deposits();
    c.bridge.pause_withdrawals();
    c.bridge.pause();
    c.bridge.unpause();
    assert!(c.bridge.are_deposits_paused());
    assert!(c.bridge.are_withdrawals_paused());
    c.bridge.unpause_deposits();
    assert!(!c.bridge.are_deposits_paused());
    assert!(c.bridge.are_withdrawals_paused());
}

#[test]
fn granular_pause_emits_distinct_events() {
    let c = setup();
    c.bridge.pause_deposits();
    assert!(last_event_field(&c, "deposits_paused_event", "version").is_some());
    c.bridge.unpause_deposits();
    assert!(last_event_field(&c, "deposits_unpaused_event", "version").is_some());
    c.bridge.pause_withdrawals();
    assert!(last_event_field(&c, "withdrawals_paused_event", "version").is_some());
    c.bridge.unpause_withdrawals();
    assert!(last_event_field(&c, "withdrawals_unpaused_event", "version").is_some());
    // none of the granular calls emitted the global events
    assert!(last_event_field(&c, "paused_event", "version").is_none());
}

#[test]
fn granular_pause_requires_admin_auth() {
    let env = Env::default();
    let id = env.register(FiatBridge, ());
    let bridge = FiatBridgeClient::new(&env, &id);
    assert!(bridge.try_pause_deposits().is_err());
    assert!(bridge.try_pause_withdrawals().is_err());
}

// ── #1682 ─────────────────────────────────────────────────────────────────

#[test]
fn event_version_is_two() {
    let c = setup();
    assert_eq!(EVENT_VERSION, 2);
    assert_eq!(c.bridge.get_event_version(), 2);
}

#[test]
fn set_min_deposit_event_has_old_and_new() {
    let c = setup();
    c.bridge.set_min_deposit(&5);
    assert_eq!(
        last_event_field(&c, "set_min_deposit_event", "old"),
        Some(i128v(1))
    );
    assert_eq!(
        last_event_field(&c, "set_min_deposit_event", "new"),
        Some(i128v(5))
    );
    c.bridge.set_min_deposit(&9);
    assert_eq!(
        last_event_field(&c, "set_min_deposit_event", "old"),
        Some(i128v(5))
    );
    assert_eq!(
        last_event_field(&c, "set_min_deposit_event", "new"),
        Some(i128v(9))
    );
}

#[test]
fn set_limit_event_has_old_and_new() {
    let c = setup();
    let admin = c.bridge.get_admin();
    let nonce = c.bridge.get_set_limit_nonce(&admin);
    c.bridge.set_limit(&c.token, &2_000i128, &nonce);
    assert_eq!(
        last_event_field(&c, "set_limit_event", "old"),
        Some(i128v(1_000_000))
    );
    assert_eq!(
        last_event_field(&c, "set_limit_event", "new"),
        Some(i128v(2_000))
    );
}

#[test]
fn set_lock_period_event_has_old_and_new() {
    let c = setup();
    c.bridge.set_lock_period(&7);
    c.bridge.set_lock_period(&9);
    assert_eq!(
        last_event_field(&c, "set_lock_period_event", "old"),
        Some(ScVal::U32(7))
    );
    assert_eq!(
        last_event_field(&c, "set_lock_period_event", "new"),
        Some(ScVal::U32(9))
    );
}

#[test]
fn numeric_setters_emit_setting_updated_with_old_and_new() {
    let c = setup();
    let check = |name: &str, old: ScVal, new: ScVal| {
        let events = c.env.events().all().filter_by_contract(&c.id);
        let mut found = false;
        for e in events.events().iter() {
            let ContractEventBody::V0(body) = &e.body;
            if !body
                .topics
                .iter()
                .any(|t| t == &sym("setting_updated_event"))
            {
                continue;
            }
            if let ScVal::Map(Some(m)) = &body.data {
                let get = |k: &str| m.iter().find(|x| x.key == sym(k)).unwrap().val.clone();
                if get("setting") == sym(name) {
                    assert_eq!(get("old"), old, "{name} old");
                    assert_eq!(get("new"), new, "{name} new");
                    assert_eq!(get("version"), ScVal::U32(EVENT_VERSION));
                    found = true;
                }
            }
        }
        assert!(found, "no setting_updated_event for {name}");
    };

    c.bridge.set_cooldown(&3);
    check("cooldown", i128v(0), i128v(3));
    c.bridge.set_anti_sandwich_delay(&4);
    check("anti_sandwich", i128v(0), i128v(4));
    c.bridge.set_fiat_limit(&500);
    check("fiat_limit", i128v(0), i128v(500));
    c.bridge.set_withdrawal_expiry(&60);
    check("wd_expiry", i128v(0), i128v(60));
    c.bridge.set_circuit_breaker_threshold(&777);
    check("cb_threshold", i128v(0), i128v(777));
    c.bridge.set_circuit_breaker_reset_window(&88);
    check("cb_reset_window", i128v(0), i128v(88));
    c.bridge.set_upgrade_delay(&2_000);
    check("upgrade_delay", i128v(1_000), i128v(2_000));
    c.bridge.set_upgrade_delay(&3_000);
    check("upgrade_delay", i128v(2_000), i128v(3_000));
    c.bridge.set_withdrawal_cooldown(&10, &50);
    check("wd_cooldown", i128v(0), i128v(10));
    check("wd_cd_threshold", i128v(0), i128v(50));
    c.bridge.set_daily_deposit_limit(&c.token, &400);
    check("daily_deposit", i128v(0), i128v(400));
}

#[test]
fn rejected_setter_emits_no_event() {
    let c = setup();
    assert!(c.bridge.try_set_cooldown(&u32::MAX).is_err());
    assert!(last_event_field(&c, "setting_updated_event", "old").is_none());
}

#[test]
fn set_oracle_event_has_old_and_new() {
    let c = setup();
    let o1 = Address::generate(&c.env);
    let o2 = Address::generate(&c.env);
    c.bridge.set_oracle(&o1);
    assert_eq!(
        last_event_field(&c, "oracle_set_event", "old"),
        None,
        "None options are omitted from event data"
    );
    assert!(last_event_field(&c, "oracle_set_event", "new").is_some());
    c.bridge.set_oracle(&o2);
    let expected_old: ScVal = (&o1).into();
    assert_eq!(
        last_event_field(&c, "oracle_set_event", "old"),
        Some(expected_old)
    );
    let expected_new: ScVal = (&o2).into();
    assert_eq!(
        last_event_field(&c, "oracle_set_event", "new"),
        Some(expected_new)
    );
}

#[test]
fn quota_slippage_cap_and_operator_limit_events_have_old_and_new() {
    let c = setup();
    c.bridge.set_withdrawal_quota(&100);
    c.bridge.set_withdrawal_quota(&200);
    assert_eq!(
        last_event_field(&c, "quota_set_event", "old"),
        Some(i128v(100))
    );
    assert_eq!(
        last_event_field(&c, "quota_set_event", "new"),
        Some(i128v(200))
    );

    c.bridge.set_slippage_threshold(&50);
    c.bridge.set_slippage_threshold(&75);
    assert_eq!(
        last_event_field(&c, "slippage_threshold_set_event", "old"),
        Some(ScVal::U32(50))
    );
    assert_eq!(
        last_event_field(&c, "slippage_threshold_set_event", "new"),
        Some(ScVal::U32(75))
    );

    c.bridge.set_limit_max_cap(&5_000_000);
    c.bridge.set_limit_max_cap(&4_000_000);
    assert_eq!(
        last_event_field(&c, "limit_max_cap_set_event", "old"),
        Some(i128v(5_000_000))
    );
    assert_eq!(
        last_event_field(&c, "limit_max_cap_set_event", "new"),
        Some(i128v(4_000_000))
    );

    let op = Address::generate(&c.env);
    c.bridge.set_operator_daily_limit(&op, &10);
    c.bridge.set_operator_daily_limit(&op, &20);
    assert_eq!(
        last_event_field(&c, "operator_daily_limit_set_event", "old"),
        Some(i128v(10))
    );
    assert_eq!(
        last_event_field(&c, "operator_daily_limit_set_event", "new"),
        Some(i128v(20))
    );

    let w1 = Address::generate(&c.env);
    let w2 = Address::generate(&c.env);
    c.bridge.set_withdraw_operator(&w1);
    assert_eq!(
        last_event_field(&c, "set_withdraw_operator_event", "old"),
        None
    );
    c.bridge.set_withdraw_operator(&w2);
    let expected_old: ScVal = (&w1).into();
    assert_eq!(
        last_event_field(&c, "set_withdraw_operator_event", "old"),
        Some(expected_old)
    );
}

// ── #1683 ─────────────────────────────────────────────────────────────────

fn queued(c: &Ctx, user: &Address) -> Result<u64, Error> {
    match c
        .bridge
        .try_request_withdrawal(user, &1, &c.token, &None, &0)
    {
        Ok(Ok(id)) => Ok(id),
        Err(Ok(e)) => Err(e),
        _ => panic!("unexpected result"),
    }
}

#[test]
fn pending_cap_defaults_and_is_settable() {
    let c = setup();
    assert_eq!(c.bridge.get_max_pending_withdrawals(), 20);
    c.bridge.set_max_pending_withdrawals(&3);
    assert_eq!(
        last_event_field(&c, "setting_updated_event", "old"),
        Some(i128v(20))
    );
    assert_eq!(
        last_event_field(&c, "setting_updated_event", "new"),
        Some(i128v(3))
    );
    assert_eq!(c.bridge.get_max_pending_withdrawals(), 3);
}

#[test]
fn requests_above_cap_are_rejected_with_typed_error() {
    let c = setup();
    let user = Address::generate(&c.env);
    deposit(&c, &user, 1_000).unwrap();
    c.bridge.set_max_pending_withdrawals(&2);
    queued(&c, &user).unwrap();
    queued(&c, &user).unwrap();
    assert_eq!(c.bridge.get_pending_withdrawal_count(&user), 2);
    assert_eq!(queued(&c, &user), Err(Error::TooManyPendingWithdrawals));
    // the rejected request left nothing behind
    assert_eq!(c.bridge.get_pending_withdrawal_count(&user), 2);
}

#[test]
fn cap_is_per_user() {
    let c = setup();
    let a = Address::generate(&c.env);
    let b = Address::generate(&c.env);
    deposit(&c, &a, 1_000).unwrap();
    deposit(&c, &b, 1_000).unwrap();
    c.bridge.set_max_pending_withdrawals(&1);
    queued(&c, &a).unwrap();
    assert_eq!(queued(&c, &a), Err(Error::TooManyPendingWithdrawals));
    queued(&c, &b).unwrap();
}

#[test]
fn cancel_frees_a_slot() {
    let c = setup();
    let user = Address::generate(&c.env);
    deposit(&c, &user, 1_000).unwrap();
    c.bridge.set_max_pending_withdrawals(&1);
    let id = queued(&c, &user).unwrap();
    assert_eq!(queued(&c, &user), Err(Error::TooManyPendingWithdrawals));
    c.bridge.cancel_withdrawal(&id);
    assert_eq!(c.bridge.get_pending_withdrawal_count(&user), 0);
    queued(&c, &user).unwrap();
}

#[test]
fn execute_frees_a_slot_only_when_fully_executed() {
    let c = setup();
    let user = Address::generate(&c.env);
    deposit(&c, &user, 1_000).unwrap();
    c.bridge.set_max_pending_withdrawals(&1);
    let id = c.bridge.request_withdrawal(&user, &10, &c.token, &None, &0);
    c.env.ledger().with_mut(|l| l.sequence_number += 10);

    // partial execution leaves the request queued → slot still taken
    let nonce = c.bridge.get_withdrawal_execution_nonce(&user);
    c.bridge.execute_withdrawal(&id, &Some(4), &0, &0, &nonce);
    assert_eq!(c.bridge.get_pending_withdrawal_count(&user), 1);
    assert_eq!(queued(&c, &user), Err(Error::TooManyPendingWithdrawals));

    let nonce = c.bridge.get_withdrawal_execution_nonce(&user);
    c.bridge.execute_withdrawal(&id, &None, &0, &0, &nonce);
    assert_eq!(c.bridge.get_pending_withdrawal_count(&user), 0);
    queued(&c, &user).unwrap();
}

#[test]
fn reclaim_frees_a_slot() {
    let c = setup();
    let user = Address::generate(&c.env);
    deposit(&c, &user, 1_000).unwrap();
    c.bridge.set_max_pending_withdrawals(&1);
    let id = queued(&c, &user).unwrap();
    c.env
        .ledger()
        .with_mut(|l| l.sequence_number += crate::WITHDRAWAL_EXPIRY_WINDOW_LEDGERS + 10);
    c.bridge.reclaim_expired_withdrawal(&id);
    assert_eq!(c.bridge.get_pending_withdrawal_count(&user), 0);
    queued(&c, &user).unwrap();
}

#[test]
fn zero_disables_the_cap_and_lowering_keeps_existing_requests() {
    let c = setup();
    let user = Address::generate(&c.env);
    deposit(&c, &user, 1_000).unwrap();
    c.bridge.set_max_pending_withdrawals(&0);
    for _ in 0..25 {
        queued(&c, &user).unwrap();
    }
    assert_eq!(c.bridge.get_pending_withdrawal_count(&user), 25);
    c.bridge.set_max_pending_withdrawals(&5);
    // existing 25 stay; new requests blocked until count < 5
    assert_eq!(queued(&c, &user), Err(Error::TooManyPendingWithdrawals));
    assert_eq!(c.bridge.get_pending_withdrawal_count(&user), 25);
}

#[test]
fn set_max_pending_withdrawals_requires_admin_auth() {
    let env = Env::default();
    let id = env.register(FiatBridge, ());
    let bridge = FiatBridgeClient::new(&env, &id);
    assert!(bridge.try_set_max_pending_withdrawals(&1).is_err());
}
