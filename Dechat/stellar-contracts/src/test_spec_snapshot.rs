//! Snapshot test for the generated contract spec (function names and types).
//!
//! The frontend bindings are generated from the contract spec, so an
//! accidental signature change in a public function silently breaks them.
//! This test decodes the spec entry of every public `FiatBridge` function and
//! compares the result with the checked-in `spec.snapshot.json`.
//!
//! Two checks run:
//! - `spec_matches_snapshot`: the decoded spec equals `spec.snapshot.json`.
//! - `every_public_fn_is_in_snapshot`: every `pub fn` in `lib.rs` appears in the
//!   list below, so a newly added entrypoint cannot escape the snapshot.
//!
//! ## Blessing an intentional change
//!
//! If a signature change is intended, regenerate the snapshot and commit it
//! together with the code change:
//!
//! ```text
//! cd Dechat/stellar-contracts
//! BLESS_SPEC_SNAPSHOT=1 cargo test test_spec_snapshot::spec_matches_snapshot
//! git diff spec.snapshot.json   # review the change
//! ```
//!
//! Adding a new public function also requires adding its `spec_xdr_<name>`
//! accessor to the `spec_bytes!` list below; `every_public_fn_is_in_snapshot`
//! fails until you do.

extern crate std;

use crate::FiatBridge;
use soroban_sdk::xdr::{Limits, ReadXdr, ScSpecEntry};
use std::format;
use std::string::String;
use std::vec::Vec;

const SNAPSHOT_PATH: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/spec.snapshot.json");
const BLESS_ENV: &str = "BLESS_SPEC_SNAPSHOT";

macro_rules! spec_bytes {
    ($($f:ident),* $(,)?) => {
        std::vec![$((stringify!($f), FiatBridge::$f().to_vec())),*]
    };
}

/// Raw `ScSpecEntry` XDR for every public `FiatBridge` function, keyed by the
/// accessor name. Must list every `pub fn` in the contract impl.
fn spec_entries() -> Vec<(&'static str, Vec<u8>)> {
    spec_bytes!(
        spec_xdr_init,
        spec_xdr_get_init_nonce,
        spec_xdr_get_set_limit_nonce,
        spec_xdr_deposit,
        spec_xdr_withdraw,
        spec_xdr_request_withdrawal,
        spec_xdr_execute_withdrawal,
        spec_xdr_cancel_withdrawal,
        spec_xdr_reclaim_expired_withdrawal,
        spec_xdr_set_limit,
        spec_xdr_register_token,
        spec_xdr_get_registered_tokens,
        spec_xdr_get_registered_tokens_count,
        spec_xdr_get_token_config,
        spec_xdr_set_token_allowlist_enabled,
        spec_xdr_add_token_allowlist,
        spec_xdr_remove_token_allowlist,
        spec_xdr_set_min_deposit,
        spec_xdr_get_min_deposit,
        spec_xdr_set_daily_deposit_limit,
        spec_xdr_set_cooldown,
        spec_xdr_set_withdrawal_cooldown,
        spec_xdr_set_lock_period,
        spec_xdr_pause,
        spec_xdr_pause_deposits,
        spec_xdr_unpause_deposits,
        spec_xdr_pause_withdrawals,
        spec_xdr_unpause_withdrawals,
        spec_xdr_are_deposits_paused,
        spec_xdr_are_withdrawals_paused,
        spec_xdr_unpause,
        spec_xdr_batch_unpause,
        spec_xdr_set_max_pending_withdrawals,
        spec_xdr_get_max_pending_withdrawals,
        spec_xdr_get_pending_withdrawal_count,
        spec_xdr_set_anti_sandwich_delay,
        spec_xdr_transfer_admin,
        spec_xdr_accept_admin,
        spec_xdr_set_oracle,
        spec_xdr_set_fiat_limit,
        spec_xdr_queue_admin_action,
        spec_xdr_execute_admin_action,
        spec_xdr_cancel_admin_action,
        spec_xdr_get_queued_admin_action,
        spec_xdr_set_operator,
        spec_xdr_set_max_operators,
        spec_xdr_set_inactivity_threshold,
        spec_xdr_get_inactivity_threshold,
        spec_xdr_get_last_admin_action_ledger,
        spec_xdr_get_set_operator_nonce,
        spec_xdr_deny_address,
        spec_xdr_heartbeat,
        spec_xdr_heartbeat_batch,
        spec_xdr_is_operator,
        spec_xdr_get_operator_heartbeat,
        spec_xdr_get_operator_nonce,
        spec_xdr_prune_inactive_operators,
        spec_xdr_queue_renounce_admin,
        spec_xdr_remove_denied_address,
        spec_xdr_is_denied,
        spec_xdr_get_denied_addresses,
        spec_xdr_get_token_allowlist,
        spec_xdr_get_token_allowlist_enabled,
        spec_xdr_accrue_fee,
        spec_xdr_cancel_renounce_admin,
        spec_xdr_get_accrued_fees,
        spec_xdr_get_accrued_fees_authenticated,
        spec_xdr_withdraw_fees,
        spec_xdr_withdraw_fees_batch,
        spec_xdr_execute_renounce_admin,
        spec_xdr_rescue_token,
        spec_xdr_get_admin,
        spec_xdr_get_token,
        spec_xdr_get_limit,
        spec_xdr_get_user_lifetime_deposited,
        spec_xdr_get_user_available_balance,
        spec_xdr_get_user_deposited,
        spec_xdr_get_daily_deposit_record,
        spec_xdr_get_total_deposited,
        spec_xdr_get_lock_period,
        spec_xdr_get_cooldown,
        spec_xdr_get_withdrawal_cooldown,
        spec_xdr_get_withdrawal_threshold,
        spec_xdr_get_slippage_threshold,
        spec_xdr_set_slippage_threshold,
        spec_xdr_set_fee_recipient,
        spec_xdr_clear_fee_recipient,
        spec_xdr_get_fee_recipient,
        spec_xdr_get_receipt_by_index,
        spec_xdr_get_withdrawal_request,
        spec_xdr_get_wq_depth,
        spec_xdr_get_wq_oldest_queued_ledger,
        spec_xdr_get_wq_oldest_age_ledgers,
        spec_xdr_get_last_deposit_ledger,
        spec_xdr_get_pending_renounce_ledger,
        spec_xdr_get_anti_sandwich_delay,
        spec_xdr_get_total_withdrawn,
        spec_xdr_get_total_liabilities,
        spec_xdr_get_config_snapshot,
        spec_xdr_set_withdrawal_quota,
        spec_xdr_get_withdrawal_quota,
        spec_xdr_set_withdrawal_expiry,
        spec_xdr_get_withdrawal_expiry,
        spec_xdr_get_user_daily_withdrawal,
        spec_xdr_get_escrow_storage_version,
        spec_xdr_migrate_escrow,
        spec_xdr_get_escrow_record,
        spec_xdr_get_migration_cursor,
        spec_xdr_execute_batch_admin,
        spec_xdr_get_event_version,
        spec_xdr_get_deploy_config_hash,
        spec_xdr_set_circuit_breaker_threshold,
        spec_xdr_set_circuit_breaker_reset_window,
        spec_xdr_get_circuit_breaker_reset_window,
        spec_xdr_reset_circuit_breaker,
        spec_xdr_get_circuit_breaker_threshold,
        spec_xdr_is_circuit_breaker_tripped,
        spec_xdr_get_next_priority_withdrawal,
        spec_xdr_set_withdraw_operator,
        spec_xdr_remove_withdraw_operator,
        spec_xdr_get_withdraw_operator,
        spec_xdr_set_upgrade_delay,
        spec_xdr_get_upgrade_delay,
        spec_xdr_propose_upgrade,
        spec_xdr_execute_upgrade,
        spec_xdr_cancel_upgrade,
        spec_xdr_get_upgrade_proposal,
        spec_xdr_get_contract_version,
        spec_xdr_get_upgrade_proposal_timing,
        spec_xdr_migrate_upgrade_proposal_timing,
        spec_xdr_propose_multisig_action,
        spec_xdr_approve_multisig_action,
        spec_xdr_revoke_multisig_approval,
        spec_xdr_execute_multisig_action,
        spec_xdr_get_multisig_proposal,
        spec_xdr_get_multisig_signers,
        spec_xdr_get_multisig_threshold,
        spec_xdr_update_multisig,
        spec_xdr_build_update_multisig_op,
        spec_xdr_build_set_limit_op,
        spec_xdr_set_limit_max_cap,
        spec_xdr_get_set_limit_max_cap,
        spec_xdr_set_operator_daily_limit,
        spec_xdr_set_emergency_recovery,
        spec_xdr_get_emergency_recovery_cap,
        spec_xdr_get_emergency_recovery_address,
        spec_xdr_trigger_emergency_recovery,
        spec_xdr_get_pending_admin,
        spec_xdr_get_fee_withdrawal_nonce,
        spec_xdr_get_upgrade_cancellation_nonce,
        spec_xdr_get_withdrawal_execution_nonce,
        spec_xdr_get_fee_withdrawal_batch_nonce,
    )
}

/// Renders the spec as deterministic JSON, one function per line.
fn render_snapshot() -> String {
    let mut lines = Vec::new();
    for (accessor, bytes) in spec_entries() {
        let entry =
            ScSpecEntry::from_xdr(bytes, Limits::none()).expect("contract spec entry must decode");
        let ScSpecEntry::FunctionV0(func) = entry else {
            panic!("{accessor} is not a function spec entry");
        };
        let name = String::from_utf8_lossy(func.name.0.as_slice()).into_owned();
        let inputs: Vec<String> = func
            .inputs
            .iter()
            .map(|input| {
                let input_name = String::from_utf8_lossy(input.name.as_slice()).into_owned();
                format!(
                    "{{\"name\":{},\"type\":{}}}",
                    json_str(&input_name),
                    json_str(&format!("{:?}", input.type_))
                )
            })
            .collect();
        let outputs: Vec<String> = func
            .outputs
            .iter()
            .map(|output| json_str(&format!("{output:?}")))
            .collect();
        lines.push(format!(
            "    {{\"name\":{},\"inputs\":[{}],\"outputs\":[{}]}}",
            json_str(&name),
            inputs.join(","),
            outputs.join(",")
        ));
    }
    let mut out = String::from("{\n  \"functions\": [\n");
    out.push_str(&lines.join(",\n"));
    out.push_str("\n  ]\n}\n");
    out
}

fn json_str(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

#[test]
fn spec_matches_snapshot() {
    let rendered = render_snapshot();
    if std::env::var(BLESS_ENV).is_ok() {
        std::fs::write(SNAPSHOT_PATH, &rendered).expect("write spec snapshot");
        return;
    }
    let expected = std::fs::read_to_string(SNAPSHOT_PATH)
        .expect("spec.snapshot.json missing; run with BLESS_SPEC_SNAPSHOT=1 to create it");
    assert_eq!(
        rendered, expected,
        "contract spec changed; if intentional, re-bless with BLESS_SPEC_SNAPSHOT=1 (see module docs)"
    );
}

#[test]
fn every_public_fn_is_in_snapshot() {
    let listed: Vec<String> = spec_entries()
        .into_iter()
        .map(|(accessor, _)| accessor.trim_start_matches("spec_xdr_").into())
        .collect();
    for line in include_str!("lib.rs").lines() {
        if let Some(rest) = line.strip_prefix("    pub fn ") {
            let name: String = rest
                .chars()
                .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
                .collect();
            assert!(
                listed.contains(&name),
                "public fn `{name}` is missing from test_spec_snapshot::spec_entries; add spec_xdr_{name} and re-bless spec.snapshot.json"
            );
        }
    }
}
