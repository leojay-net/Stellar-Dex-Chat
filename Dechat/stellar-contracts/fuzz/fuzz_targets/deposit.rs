#![no_main]

use libfuzzer_sys::fuzz_target;
use soroban_sdk::{testutils::Address as _, Address, Bytes, Env, Vec};
use stellar_contracts::{FiatBridge, FiatBridgeClient};

fuzz_target!(|data: &[u8]| {
    if data.len() < 16 {
        return;
    }
    let amount = i128::from_le_bytes(data[0..16].try_into().unwrap()).saturating_abs();
    let env = Env::default();
    env.mock_all_auths();
    let admin = Address::generate(&env);
    let token_admin = Address::generate(&env);
    let token = env.register_stellar_asset_contract_v2(token_admin).address();
    let contract_id = env.register(FiatBridge, ());
    let bridge = FiatBridgeClient::new(&env, &contract_id);
    let signers = Vec::from_array(&env, [admin.clone()]);
    let _ = bridge.try_init(&admin, &token, &i128::MAX, &1, &signers, &1, &0);
    let user = Address::generate(&env);
    let _ = bridge.try_deposit(
        &user,
        &amount,
        &token,
        &Bytes::new(&env),
        &0,
        &0,
        &None,
    );
});
