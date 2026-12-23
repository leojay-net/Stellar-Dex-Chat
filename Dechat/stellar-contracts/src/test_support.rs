#![cfg(test)]

use crate::{FiatBridge, FiatBridgeClient};
use soroban_sdk::{
    testutils::Address as _,
    token::StellarAssetClient,
    vec, Address, Env,
};

pub struct Fixture<'a> {
    pub env: Env,
    pub admin: Address,
    pub contract_id: Address,
    pub bridge: FiatBridgeClient<'a>,
    pub token_addr: Address,
    pub token_sac: StellarAssetClient<'a>,
}

impl<'a> Fixture<'a> {
    pub fn new(limit: i128) -> Fixture<'a> {
        let env = Env::default();
        env.mock_all_auths();

        let admin = Address::generate(&env);
        let token_admin = Address::generate(&env);
        let token_addr = env
            .register_stellar_asset_contract_v2(token_admin)
            .address();
        let token_sac = StellarAssetClient::new(&env, &token_addr);
        let contract_id = env.register(FiatBridge, ());
        let bridge = FiatBridgeClient::new(&env, &contract_id);
        let signers = vec![&env, admin.clone()];
        bridge.init(&admin, &token_addr, &1_000_000, &1, &signers, &1, &0);
        bridge.set_limit(&token_addr, &limit, &0);

        Fixture {
            env,
            admin,
            contract_id,
            bridge,
            token_addr,
            token_sac,
        }
    }
}

impl Fixture<'_> {
    pub fn fund(&self, user: &Address, amount: i128) {
        self.token_sac.mint(user, &amount);
    }

    pub fn next_nonce(&self, operation: &str) -> u64 {
        match operation {
            "set_limit" => self.bridge.get_set_limit_nonce(&self.admin),
            _ => panic!("unsupported fixture operation: {operation}"),
        }
    }
}
