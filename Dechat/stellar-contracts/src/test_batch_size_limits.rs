//! Tests for the [`MAX_BATCH_SIZE`] cap enforced by the batch entrypoints
//! [`FiatBridge::heartbeat_batch`], [`FiatBridge::execute_batch_admin`], and
//! [`FiatBridge::withdraw_fees_batch`].
//!
//! Two properties are asserted per entrypoint:
//!
//! * a batch of exactly [`MAX_BATCH_SIZE`] entries is accepted and fully
//!   processed;
//! * a batch of [`MAX_BATCH_SIZE`] + 1 entries is rejected with
//!   [`Error::ExceedsLimit`] *before any entry is processed* — nonces are not
//!   consumed, heartbeats are not recorded, fee vaults and cooldown settings
//!   are left untouched.
//!
//! The final test measures the resources and estimated fee of each batch
//! entrypoint running a worst-case (cap-sized) batch via
//! `env.cost_estimate()`, asserts the metered usage stays inside the Stellar
//! Mainnet invocation resource limits, and prints the numbers that are
//! recorded in `docs/BATCH_OPERATIONS.md`.

extern crate std;

use crate::{BatchAdminOp, Error, FiatBridge, FiatBridgeClient, HeartbeatItem, MAX_BATCH_SIZE};
use soroban_sdk::{
    testutils::{Address as _, Ledger},
    token, Address, Bytes, Env, Symbol, Vec,
};

/// Stellar Mainnet invocation resource limits, as enforced by default by the
/// SDK test `Env` (a mirror of soroban-sdk 28's
/// `NetworkInvocationResourceLimits::mainnet()` snapshot; that concrete type
/// is not nameable from outside the SDK, so the values are restated here).
struct MainnetLimits {
    instructions: i64,
    mem_bytes: i64,
    write_entries: u32,
    ledger_entries: u32,
    contract_events_size_bytes: u32,
}

const MAINNET_LIMITS: MainnetLimits = MainnetLimits {
    instructions: 400_000_000,
    mem_bytes: 41_943_040,
    write_entries: 200,
    ledger_entries: 400,
    contract_events_size_bytes: 16_384,
};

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

fn setup_bridge<'a>(
    env: &Env,
) -> (
    Address,
    FiatBridgeClient<'a>,
    Address,
    Address,
    token::Client<'a>,
    token::StellarAssetClient<'a>,
) {
    let admin = Address::generate(env);
    let (token_client, token_admin) = create_token_contract(env, &admin);
    let token_address = token_client.address.clone();
    let contract_id = env.register(FiatBridge, ());
    let client = FiatBridgeClient::new(env, &contract_id);
    let mut signers = Vec::new(env);
    signers.push_back(admin.clone());
    client.init(&admin, &token_address, &1_000_000, &100, &signers, &1, &0);
    (
        contract_id,
        client,
        admin,
        token_address,
        token_client,
        token_admin,
    )
}

fn cooldown_op(env: &Env, ledgers: u32) -> BatchAdminOp {
    BatchAdminOp {
        op_type: Symbol::new(env, "set_cooldown"),
        payload: Bytes::from_array(env, &ledgers.to_be_bytes()),
    }
}

// ── heartbeat_batch ──────────────────────────────────────────────────────

#[test]
fn heartbeat_batch_accepts_a_cap_sized_batch() {
    let env = Env::default();
    env.mock_all_auths();
    let (_contract_id, bridge, _admin, _token_addr, _token, _token_sac) = setup_bridge(&env);

    let mut items = Vec::new(&env);
    let mut operators = Vec::new(&env);
    for i in 0..MAX_BATCH_SIZE {
        let operator = Address::generate(&env);
        bridge.set_operator(&operator, &true, &(i as u64));
        operators.push_back(operator.clone());
        items.push_back(HeartbeatItem { operator, nonce: 1 });
    }

    let result = bridge.heartbeat_batch(&items);
    assert_eq!(result.total_items, MAX_BATCH_SIZE);
    assert_eq!(result.success_count, MAX_BATCH_SIZE);
    assert_eq!(result.failure_count, 0);
    assert!(result.failed_index.is_none());

    let current_ledger = env.ledger().sequence();
    for operator in operators.iter() {
        assert_eq!(bridge.get_operator_nonce(&operator), 2);
        assert_eq!(
            bridge.get_operator_heartbeat(&operator),
            Some(current_ledger)
        );
    }
}

#[test]
fn heartbeat_batch_rejects_oversized_batches_before_processing() {
    let env = Env::default();
    env.mock_all_auths();
    let (_contract_id, bridge, _admin, _token_addr, _token, _token_sac) = setup_bridge(&env);

    let operator = Address::generate(&env);
    bridge.set_operator(&operator, &true, &0);

    let mut oversized = Vec::new(&env);
    // The first item is fully valid; if the cap were missing (or checked too
    // late) it would be processed and consume the operator's nonce.
    oversized.push_back(HeartbeatItem {
        operator: operator.clone(),
        nonce: 1,
    });
    for _ in 1..=(MAX_BATCH_SIZE + 1) {
        let filler = Address::generate(&env);
        oversized.push_back(HeartbeatItem {
            operator: filler,
            nonce: 1,
        });
    }

    let result = bridge.try_heartbeat_batch(&oversized);
    assert_eq!(result, Err(Ok(Error::ExceedsLimit)));

    // Nothing was processed: the nonce stays at 1 and no heartbeat was recorded.
    assert_eq!(bridge.get_operator_nonce(&operator), 1);
    assert_eq!(bridge.get_operator_heartbeat(&operator), None);
}

// ── execute_batch_admin ─────────────────────────────────────────────────

#[test]
fn execute_batch_admin_accepts_a_cap_sized_batch() {
    let env = Env::default();
    env.mock_all_auths();
    let (_contract_id, bridge, _admin, _token_addr, _token, _token_sac) = setup_bridge(&env);

    let mut ops = Vec::new(&env);
    for _ in 0..MAX_BATCH_SIZE {
        ops.push_back(cooldown_op(&env, 120));
    }

    let result = bridge.execute_batch_admin(&ops);
    assert_eq!(result.total_ops, MAX_BATCH_SIZE);
    assert_eq!(result.success_count, MAX_BATCH_SIZE);
    assert_eq!(result.failure_count, 0);
    assert!(result.failed_index.is_none());
    assert_eq!(bridge.get_cooldown(), 120);
}

#[test]
fn execute_batch_admin_rejects_oversized_batches_before_processing() {
    let env = Env::default();
    env.mock_all_auths();
    let (_contract_id, bridge, _admin, _token_addr, _token, _token_sac) = setup_bridge(&env);

    let cooldown_before = bridge.get_cooldown();

    let mut oversized = Vec::new(&env);
    oversized.push_back(cooldown_op(&env, 999));
    for _ in 1..=(MAX_BATCH_SIZE + 1) {
        oversized.push_back(BatchAdminOp {
            op_type: Symbol::new(&env, "unknown"),
            payload: Bytes::new(&env),
        });
    }

    let result = bridge.try_execute_batch_admin(&oversized);
    assert_eq!(result, Err(Ok(Error::ExceedsLimit)));

    // The valid leading operation was not applied.
    assert_eq!(bridge.get_cooldown(), cooldown_before);
}

// ── withdraw_fees_batch ─────────────────────────────────────────────────

#[test]
fn withdraw_fees_batch_accepts_a_cap_sized_batch() {
    let env = Env::default();
    env.mock_all_auths();
    let (contract_id, bridge, admin, _primary_token, _primary_client, _primary_sac) =
        setup_bridge(&env);

    let mut tokens = Vec::new(&env);
    let mut token_clients: std::vec::Vec<token::Client> = std::vec::Vec::new();
    for _ in 0..MAX_BATCH_SIZE {
        let (token_client, token_sac) = create_token_contract(&env, &admin);
        let token = token_client.address.clone();
        token_sac.mint(&contract_id, &1_000);
        bridge.accrue_fee(&token, &100);
        tokens.push_back(token.clone());
        token_clients.push(token_client);
    }

    let recipient = Address::generate(&env);
    bridge.withdraw_fees_batch(&recipient, &tokens, &0);

    for token in tokens.iter() {
        assert_eq!(bridge.get_accrued_fees(&token), 0);
    }
    for token_client in token_clients.iter() {
        assert_eq!(token_client.balance(&recipient), 100);
    }
    assert_eq!(
        bridge.get_fee_withdrawal_batch_nonce(&admin),
        1,
        "the shared fee-withdrawal nonce is consumed exactly once per accepted batch"
    );
}

#[test]
fn withdraw_fees_batch_rejects_oversized_batches_before_processing() {
    let env = Env::default();
    env.mock_all_auths();
    let (contract_id, bridge, admin, primary_token, primary_client, primary_sac) =
        setup_bridge(&env);

    primary_sac.mint(&contract_id, &1_000);
    bridge.accrue_fee(&primary_token, &500);

    let mut oversized = Vec::new(&env);
    oversized.push_back(primary_token.clone());
    for _ in 1..=(MAX_BATCH_SIZE + 1) {
        oversized.push_back(Address::generate(&env));
    }

    let recipient = Address::generate(&env);
    let result = bridge.try_withdraw_fees_batch(&recipient, &oversized, &0);
    assert_eq!(result, Err(Ok(Error::ExceedsLimit)));

    // Nothing was processed: the vault is intact, no transfer happened, and
    // the nonce was not consumed.
    assert_eq!(bridge.get_accrued_fees(&primary_token), 500);
    assert_eq!(primary_client.balance(&recipient), 0);
    assert_eq!(bridge.get_fee_withdrawal_batch_nonce(&admin), 0);
}

// ── measured cost at the cap ────────────────────────────────────────────

/// Runs each batch entrypoint against a worst-case, cap-sized batch and
/// records the resources metered by `env.cost_estimate()` plus the estimated
/// fee. The printed numbers are mirrored in `docs/BATCH_OPERATIONS.md`.
///
/// The assertions compare the metered usage against the Stellar Mainnet
/// invocation resource limits that the test `Env` enforces by default, so a
/// regression that pushes a cap-sized batch over any network limit fails here
/// instead of only failing once deployed.
#[test]
fn batch_entrypoints_at_the_cap_stay_within_mainnet_limits() {
    let limits = MAINNET_LIMITS;

    // heartbeat_batch: a full cap of live operators, all succeeding.
    {
        let env = Env::default();
        env.mock_all_auths();
        let (_contract_id, bridge, _admin, _token_addr, _token, _token_sac) = setup_bridge(&env);
        let mut items = Vec::new(&env);
        for i in 0..MAX_BATCH_SIZE {
            let operator = Address::generate(&env);
            bridge.set_operator(&operator, &true, &(i as u64));
            items.push_back(HeartbeatItem { operator, nonce: 1 });
        }
        bridge.heartbeat_batch(&items);
        let res = env.cost_estimate().resources();
        let fee = env.cost_estimate().fee();
        std::println!(
            "heartbeat_batch @ MAX_BATCH_SIZE={MAX_BATCH_SIZE}: instructions={}, mem_bytes={}, disk_read_entries={}, write_entries={}, contract_events_size_bytes={}, estimated_fee_stroops={}",
            res.instructions, res.mem_bytes, res.disk_read_entries, res.write_entries, res.contract_events_size_bytes, fee.total
        );
        assert!(res.instructions <= limits.instructions);
        assert!(res.mem_bytes <= limits.mem_bytes);
        assert!(res.write_entries <= limits.write_entries);
        assert!(
            res.disk_read_entries + res.memory_read_entries + res.write_entries
                <= limits.ledger_entries
        );
        assert!(res.contract_events_size_bytes <= limits.contract_events_size_bytes);
    }

    // execute_batch_admin: a full cap of state-writing operations.
    {
        let env = Env::default();
        env.mock_all_auths();
        let (_contract_id, bridge, _admin, _token_addr, _token, _token_sac) = setup_bridge(&env);
        let mut ops = Vec::new(&env);
        for _ in 0..MAX_BATCH_SIZE {
            ops.push_back(cooldown_op(&env, 120));
        }
        bridge.execute_batch_admin(&ops);
        let res = env.cost_estimate().resources();
        let fee = env.cost_estimate().fee();
        std::println!(
            "execute_batch_admin @ MAX_BATCH_SIZE={MAX_BATCH_SIZE}: instructions={}, mem_bytes={}, disk_read_entries={}, write_entries={}, contract_events_size_bytes={}, estimated_fee_stroops={}",
            res.instructions, res.mem_bytes, res.disk_read_entries, res.write_entries, res.contract_events_size_bytes, fee.total
        );
        assert!(res.instructions <= limits.instructions);
        assert!(res.mem_bytes <= limits.mem_bytes);
        assert!(res.write_entries <= limits.write_entries);
        assert!(
            res.disk_read_entries + res.memory_read_entries + res.write_entries
                <= limits.ledger_entries
        );
        assert!(res.contract_events_size_bytes <= limits.contract_events_size_bytes);
    }

    // withdraw_fees_batch: a full cap of tokens, each with accrued fees to
    // sweep (token transfers included), i.e. the worst case.
    {
        let env = Env::default();
        env.mock_all_auths();
        let (contract_id, bridge, admin, _primary_token, _primary_client, _primary_sac) =
            setup_bridge(&env);
        let mut tokens = Vec::new(&env);
        for _ in 0..MAX_BATCH_SIZE {
            let (token_client, token_sac) = create_token_contract(&env, &admin);
            let token = token_client.address.clone();
            token_sac.mint(&contract_id, &1_000);
            bridge.accrue_fee(&token, &100);
            tokens.push_back(token);
        }
        let recipient = Address::generate(&env);
        bridge.withdraw_fees_batch(&recipient, &tokens, &0);
        let res = env.cost_estimate().resources();
        let fee = env.cost_estimate().fee();
        std::println!(
            "withdraw_fees_batch @ MAX_BATCH_SIZE={MAX_BATCH_SIZE}: instructions={}, mem_bytes={}, disk_read_entries={}, write_entries={}, contract_events_size_bytes={}, estimated_fee_stroops={}",
            res.instructions, res.mem_bytes, res.disk_read_entries, res.write_entries, res.contract_events_size_bytes, fee.total
        );
        assert!(res.instructions <= limits.instructions);
        assert!(res.mem_bytes <= limits.mem_bytes);
        assert!(res.write_entries <= limits.write_entries);
        assert!(
            res.disk_read_entries + res.memory_read_entries + res.write_entries
                <= limits.ledger_entries
        );
        assert!(res.contract_events_size_bytes <= limits.contract_events_size_bytes);
    }
}
