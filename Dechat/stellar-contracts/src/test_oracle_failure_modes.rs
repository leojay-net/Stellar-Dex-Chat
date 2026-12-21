//! Table-driven tests for oracle failure modes in `deposit` and
//! `execute_withdrawal` (#1914).
//!
//! `validate_fiat_limit` (called by `deposit`) and the slippage block inside
//! `execute_withdrawal` share the same oracle interaction pattern:
//!
//! ```text
//! oracle.get_price(token).unwrap_or(0)   →  if <= 0 { OraclePriceInvalid }
//! ```
//!
//! The cases exercised here:
//!
//! | # | Oracle present | fiat_limit | get_price  | expected result      |
//! |---|---------------|------------|------------|----------------------|
//! | 1 | no            | 0          | —          | Ok (skipped)         |
//! | 2 | no            | > 0        | —          | Err(OracleNotSet)    |
//! | 3 | yes           | > 0        | None       | Err(OraclePriceInvalid) |
//! | 4 | yes           | > 0        | Some(0)    | Err(OraclePriceInvalid) |
//! | 5 | yes           | > 0        | Some(-1)   | Err(OraclePriceInvalid) |
//! | 6 | yes           | > 0        | Some(+)    | Ok                   |
//!
//! `execute_withdrawal` additionally gates oracle lookup on `expected_price > 0`:
//!
//! | # | expected_price | Oracle     | get_price | expected result         |
//! |---|---------------|------------|-----------|-------------------------|
//! | 7 | 0             | not set    | —         | Ok (oracle not reached) |
//! | 8 | > 0           | not set    | —         | Err(OracleNotSet)       |
//! | 9 | > 0           | yes        | None      | Err(OraclePriceInvalid) |

#![cfg(test)]
extern crate std;

use crate::{Error, FiatBridge, FiatBridgeClient};
use soroban_sdk::{
    contract, contractimpl,
    testutils::{Address as _, Ledger},
    token, Address, Bytes, Env, Vec,
};

// ── Configurable mock oracle contracts ───────────────────────────────────────

/// Returns a valid positive price (1.00 USD = 10_000_000).
#[contract]
pub struct OracleValidPrice;

#[contractimpl]
impl OracleValidPrice {
    pub fn get_price(_env: Env, _token: Address) -> Option<i128> {
        Some(10_000_000)
    }
}

/// Returns `None` — simulates a feed that has no price for the token.
#[contract]
pub struct OracleReturnsNone;

#[contractimpl]
impl OracleReturnsNone {
    pub fn get_price(_env: Env, _token: Address) -> Option<i128> {
        None
    }
}

/// Returns `Some(0)` — a zero price that must be treated as invalid.
#[contract]
pub struct OracleReturnsZero;

#[contractimpl]
impl OracleReturnsZero {
    pub fn get_price(_env: Env, _token: Address) -> Option<i128> {
        Some(0)
    }
}

/// Returns `Some(-1)` — a negative price that must be treated as invalid.
#[contract]
pub struct OracleReturnsNegative;

#[contractimpl]
impl OracleReturnsNegative {
    pub fn get_price(_env: Env, _token: Address) -> Option<i128> {
        Some(-1_000_000)
    }
}

// ── Setup helpers ─────────────────────────────────────────────────────────────

fn create_token<'a>(
    env: &Env,
    admin: &Address,
) -> (Address, token::Client<'a>, token::StellarAssetClient<'a>) {
    let addr = env
        .register_stellar_asset_contract_v2(admin.clone())
        .address();
    (
        addr.clone(),
        token::Client::new(env, &addr),
        token::StellarAssetClient::new(env, &addr),
    )
}

/// Returns (bridge_contract, client, admin, token_addr, token_client, token_sac).
/// `fiat_limit` configures the per-user 24-hour USD-cent cap set via
/// `set_fiat_limit`. It is kept separate from the token transfer limit that
/// `init` requires, which is always set to a permissive 1_000_000_000.
fn setup_bridge(
    env: &Env,
    fiat_limit: i128,
) -> (
    Address,
    FiatBridgeClient<'_>,
    Address,
    Address,
    token::Client<'_>,
    token::StellarAssetClient<'_>,
) {
    let admin = Address::generate(env);
    let token_admin = Address::generate(env);
    let (token_addr, token_client, token_sac) = create_token(env, &token_admin);
    let contract_id = env.register(FiatBridge, ());
    let bridge = FiatBridgeClient::new(env, &contract_id);
    let mut signers = Vec::new(env);
    signers.push_back(admin.clone());
    // `init` requires limit > 0; use a large permissive value.
    bridge.init(&admin, &token_addr, &1_000_000_000, &1, &signers, &1, &0);
    // Configure the fiat rolling limit separately (0 means disabled).
    bridge.set_fiat_limit(&fiat_limit);
    (
        contract_id,
        bridge,
        admin,
        token_addr,
        token_client,
        token_sac,
    )
}

// ── deposit: oracle failure mode tests ───────────────────────────────────────

/// Case 1: no oracle, fiat_limit == 0 → deposit succeeds (oracle path skipped).
#[test]
fn deposit_no_oracle_no_fiat_limit_succeeds() {
    let env = Env::default();
    env.mock_all_auths();

    let (_, bridge, _, token_addr, _, token_sac) = setup_bridge(&env, 0);
    let user = Address::generate(&env);
    token_sac.mint(&user, &1_000);

    bridge.deposit(&user, &500, &token_addr, &Bytes::new(&env), &0, &0, &None);
    // No assertion needed beyond "did not panic / return error".
}

/// Case 2: no oracle set but fiat_limit > 0 → `OracleNotSet`.
#[test]
fn deposit_fiat_limit_set_but_no_oracle_returns_oracle_not_set() {
    let env = Env::default();
    env.mock_all_auths();

    let (_, bridge, _, token_addr, _, token_sac) = setup_bridge(&env, 100_000);
    let user = Address::generate(&env);
    token_sac.mint(&user, &10_000);

    let result = bridge.try_deposit(&user, &1_000, &token_addr, &Bytes::new(&env), &0, &0, &None);
    assert_eq!(result, Err(Ok(Error::OracleNotSet)));
}

/// Case 3: oracle returns `None` → `OraclePriceInvalid`.
#[test]
fn deposit_oracle_returns_none_gives_oracle_price_invalid() {
    let env = Env::default();
    env.mock_all_auths();

    let (_, bridge, _, token_addr, _, token_sac) = setup_bridge(&env, 100_000);
    let oracle_id = env.register(OracleReturnsNone, ());
    bridge.set_oracle(&oracle_id);

    let user = Address::generate(&env);
    token_sac.mint(&user, &10_000);

    let result = bridge.try_deposit(&user, &1_000, &token_addr, &Bytes::new(&env), &0, &0, &None);
    assert_eq!(result, Err(Ok(Error::OraclePriceInvalid)));
}

/// Case 4: oracle returns `Some(0)` → `OraclePriceInvalid`.
#[test]
fn deposit_oracle_returns_zero_gives_oracle_price_invalid() {
    let env = Env::default();
    env.mock_all_auths();

    let (_, bridge, _, token_addr, _, token_sac) = setup_bridge(&env, 100_000);
    let oracle_id = env.register(OracleReturnsZero, ());
    bridge.set_oracle(&oracle_id);

    let user = Address::generate(&env);
    token_sac.mint(&user, &10_000);

    let result = bridge.try_deposit(&user, &1_000, &token_addr, &Bytes::new(&env), &0, &0, &None);
    assert_eq!(result, Err(Ok(Error::OraclePriceInvalid)));
}

/// Case 5: oracle returns a negative price → `OraclePriceInvalid`.
#[test]
fn deposit_oracle_returns_negative_gives_oracle_price_invalid() {
    let env = Env::default();
    env.mock_all_auths();

    let (_, bridge, _, token_addr, _, token_sac) = setup_bridge(&env, 100_000);
    let oracle_id = env.register(OracleReturnsNegative, ());
    bridge.set_oracle(&oracle_id);

    let user = Address::generate(&env);
    token_sac.mint(&user, &10_000);

    let result = bridge.try_deposit(&user, &1_000, &token_addr, &Bytes::new(&env), &0, &0, &None);
    assert_eq!(result, Err(Ok(Error::OraclePriceInvalid)));
}

/// Case 6: valid oracle with fiat_limit > 0 → deposit succeeds.
#[test]
fn deposit_valid_oracle_with_fiat_limit_succeeds() {
    let env = Env::default();
    env.mock_all_auths();

    // fiat_limit = 10_000_000 USD-cents (large enough to not trip the limit)
    let (_, bridge, _, token_addr, _, token_sac) = setup_bridge(&env, 10_000_000);
    let oracle_id = env.register(OracleValidPrice, ());
    bridge.set_oracle(&oracle_id);

    let user = Address::generate(&env);
    token_sac.mint(&user, &10_000);

    bridge.deposit(&user, &100, &token_addr, &Bytes::new(&env), &0, &0, &None);
}

// ── execute_withdrawal: oracle failure mode tests ─────────────────────────────

/// Helper: queue and return a withdrawal request id.
fn queue_withdrawal(
    env: &Env,
    bridge: &FiatBridgeClient<'_>,
    user: &Address,
    token_addr: &Address,
    token_sac: &token::StellarAssetClient<'_>,
    amount: i128,
) -> u64 {
    token_sac.mint(user, &amount);
    bridge.deposit(user, &amount, token_addr, &Bytes::new(env), &0, &0, &None);
    bridge.request_withdrawal(user, &amount, token_addr, &None, &0)
}

/// Case 7: `expected_price == 0` → oracle is never consulted; withdrawal succeeds
/// even when no oracle is set.
#[test]
fn execute_withdrawal_zero_expected_price_skips_oracle() {
    let env = Env::default();
    env.mock_all_auths();

    let (_, bridge, _, token_addr, _, token_sac) = setup_bridge(&env, 0);
    let user = Address::generate(&env);

    let req_id = queue_withdrawal(&env, &bridge, &user, &token_addr, &token_sac, 500);

    // Advance past lock period (default = 1).
    env.ledger().with_mut(|l| l.sequence_number += 10);

    let nonce = bridge.get_withdrawal_execution_nonce(&user);
    bridge.execute_withdrawal(&req_id, &None, &0, &0, &nonce);
}

/// Case 8: `expected_price > 0` but no oracle set → `OracleNotSet`.
#[test]
fn execute_withdrawal_expected_price_set_no_oracle_returns_oracle_not_set() {
    let env = Env::default();
    env.mock_all_auths();

    let (_, bridge, _, token_addr, _, token_sac) = setup_bridge(&env, 0);
    let user = Address::generate(&env);

    let req_id = queue_withdrawal(&env, &bridge, &user, &token_addr, &token_sac, 500);
    env.ledger().with_mut(|l| l.sequence_number += 10);

    let nonce = bridge.get_withdrawal_execution_nonce(&user);
    let result = bridge.try_execute_withdrawal(&req_id, &None, &10_000_000, &0, &nonce);
    assert_eq!(result, Err(Ok(Error::OracleNotSet)));
}

/// Case 9: `expected_price > 0`, oracle set but returns `None` → `OraclePriceInvalid`.
#[test]
fn execute_withdrawal_oracle_returns_none_gives_oracle_price_invalid() {
    let env = Env::default();
    env.mock_all_auths();

    let (_, bridge, _, token_addr, _, token_sac) = setup_bridge(&env, 0);

    // Queue the withdrawal first (no oracle yet, so deposit is not gated).
    let user = Address::generate(&env);
    let req_id = queue_withdrawal(&env, &bridge, &user, &token_addr, &token_sac, 500);

    // Now install the bad oracle; it only affects execute_withdrawal.
    let oracle_id = env.register(OracleReturnsNone, ());
    bridge.set_oracle(&oracle_id);

    env.ledger().with_mut(|l| l.sequence_number += 10);

    let nonce = bridge.get_withdrawal_execution_nonce(&user);
    let result = bridge.try_execute_withdrawal(&req_id, &None, &10_000_000, &0, &nonce);
    assert_eq!(result, Err(Ok(Error::OraclePriceInvalid)));
}
