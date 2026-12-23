//! Property tests for the FiatBridge accounting counters.
//!
//! Runs random sequences of deposit / request_withdrawal / cancel_withdrawal /
//! admin withdraw / accrue_fee against the contract and a small in-test model,
//! then checks after every step that:
//!
//! 1. `get_total_deposited`, `get_total_withdrawn` and `get_total_liabilities`
//!    match the model exactly;
//! 2. `total_withdrawn <= total_deposited`;
//! 3. `total_liabilities <= total_deposited - total_withdrawn` (pending
//!    withdrawal requests are always covered by the net deposited amount).
//!
//! Fee accrual and rescue do not touch these counters; accrue_fee is included
//! so the test also asserts that fees leave them unchanged.
//!
//! Note: `total_liabilities` only tracks *pending* withdrawal requests, so it
//! is not equal to `total_deposited - total_withdrawn` in general. The model
//! tracks each counter separately instead.
//!
//! Failing cases are persisted by proptest to
//! `proptest-regressions/test_accounting_invariant_proptest.txt`.

extern crate std;

use crate::{FiatBridge, FiatBridgeClient};
use proptest::prelude::*;
use soroban_sdk::{testutils::Address as _, token, vec, Address, Bytes, Env};
use std::vec::Vec as StdVec;

#[derive(Debug, Clone)]
enum Op {
    Deposit(i128),
    RequestWithdrawal(i128),
    CancelWithdrawal(usize),
    AdminWithdraw(i128),
    AccrueFee(i128),
}

fn op_strategy() -> impl Strategy<Value = Op> {
    prop_oneof![
        (0i128..=1_500_000).prop_map(Op::Deposit),
        (0i128..=1_500_000).prop_map(Op::RequestWithdrawal),
        any::<usize>().prop_map(Op::CancelWithdrawal),
        (0i128..=1_500_000).prop_map(Op::AdminWithdraw),
        (0i128..=1_000_000).prop_map(Op::AccrueFee),
    ]
}

/// Mirror of the counters, updated only when the contract call succeeds.
#[derive(Default)]
struct Model {
    deposited: i128,
    withdrawn: i128,
    /// (request_id, amount) for each pending withdrawal request.
    pending: StdVec<(u64, i128)>,
}

impl Model {
    fn liabilities(&self) -> i128 {
        self.pending.iter().map(|(_, amount)| amount).sum()
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    #[test]
    fn accounting_counters_reconcile_over_random_sequences(
        ops in proptest::collection::vec(op_strategy(), 1..24),
    ) {
        let env = Env::default();
        env.mock_all_auths();

        let admin = Address::generate(&env);
        let token_addr = env
            .register_stellar_asset_contract_v2(admin.clone())
            .address();
        let token_admin = token::StellarAssetClient::new(&env, &token_addr);
        let contract_id = env.register(FiatBridge, ());
        let bridge = FiatBridgeClient::new(&env, &contract_id);
        let signers = vec![&env, admin.clone()];
        bridge.init(&admin, &token_addr, &1_000_000, &100, &signers, &1, &0);

        let user = Address::generate(&env);
        token_admin.mint(&user, &1_000_000_000_000i128);

        let reference = Bytes::from_slice(&env, b"prop");
        let mut model = Model::default();

        for op in ops {
            match op {
                Op::Deposit(amount) => {
                    if bridge
                        .try_deposit(&user, &amount, &token_addr, &reference, &0, &0, &None)
                        .is_ok()
                    {
                        model.deposited += amount;
                    }
                }
                Op::RequestWithdrawal(amount) => {
                    if let Ok(Ok(id)) =
                        bridge.try_request_withdrawal(&user, &amount, &token_addr, &None, &0)
                    {
                        model.pending.push((id, amount));
                    }
                }
                Op::CancelWithdrawal(index) => {
                    if !model.pending.is_empty() {
                        let pos = index % model.pending.len();
                        let (id, _) = model.pending[pos];
                        if bridge.try_cancel_withdrawal(&id).is_ok() {
                            model.pending.remove(pos);
                        }
                    }
                }
                Op::AdminWithdraw(amount) => {
                    if bridge
                        .try_withdraw(&admin, &user, &amount, &token_addr)
                        .is_ok()
                    {
                        model.withdrawn += amount;
                    }
                }
                Op::AccrueFee(amount) => {
                    // Fees live in a separate vault and must not move the counters.
                    let _ = bridge.try_accrue_fee(&token_addr, &amount);
                }
            }

            let deposited = bridge.get_total_deposited();
            let withdrawn = bridge.get_total_withdrawn();
            let liabilities = bridge.get_total_liabilities();

            prop_assert_eq!(deposited, model.deposited);
            prop_assert_eq!(withdrawn, model.withdrawn);
            prop_assert_eq!(liabilities, model.liabilities());
            prop_assert!(withdrawn <= deposited);
            prop_assert!(liabilities <= deposited - withdrawn);
        }
    }
}
