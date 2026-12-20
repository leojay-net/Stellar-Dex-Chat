# Contract event reference

Every `#[contractevent]` struct in `src/lib.rs`. Each event carries a leading `version` field; data fields follow in declaration order.

## How events are shaped

- **Topic.** Each `#[contractevent]` struct publishes one topic: its name in snake_case as a `Symbol` (`DepositEvent` becomes `deposit_event`). Filter on this when subscribing via RPC `getEvents`.
- **Data.** The struct fields are published as a map in declaration order. `version` is always the first field.
- **Versioning.** `version` is the payload schema version. A breaking change to a field list bumps it, so indexers should branch on it rather than on field presence.
- **Atomicity.** Events are part of the transaction. If the call reverts, its events are discarded, so a seen event means the state change was committed.
- **Ordering.** Events within one invocation are emitted in execution order. For example `deposit` emits `DepositEvent` and then `ReceiptIssuedEvent`.
- **Views emit nothing.** Read-only functions never emit events (enforced by `test_view_functions_emit_no_events`).
- **Adding an event.** Add Rustdoc to the struct (topic, fields, emitting function), add a row to the table below, and keep fields append-only where possible.

## Event table

The `events_doc` test in `src/lib.rs` fails if a struct is missing from this table.

| Event struct | Fields (in order) | Emitted by |
|---|---|---|
| `DeployHashEvent` | `version: u32`, `config_hash: BytesN<32>` | `init` |
| `DepositEvent` | `version: u32`, `from: Address`, `token: Address`, `amount: i128`, `receipt_id: BytesN<32>`, `by: Address`, `ledger: u32` | `deposit` |
| `ReceiptIssuedEvent` | `version: u32`, `receipt_id: BytesN<32>`, `memo_hash: Option<BytesN<32>>` | `deposit` |
| `WithdrawEvent` | `version: u32`, `to: Address`, `token: Address`, `amount: i128`, `by: Address`, `ledger: u32` | `withdraw` |
| `WithdrawalRequestedEvent` | `version: u32`, `to: Address`, `request_id: u64`, `memo_hash: Option<BytesN<32>>` | `request_withdrawal` |
| `WithdrawalExecutedEvent` | `version: u32`, `request_id: u64`, `to: Address`, `amount: i128`, `nonce: u64` | `execute_withdrawal` |
| `WithdrawalCancelledEvent` | `version: u32`, `request_id: u64` | `cancel_withdrawal` |
| `FeeAccruedEvent` | `version: u32`, `token: Address`, `amount: i128` | `accrue_fee` |
| `RefundEvent` | `version: u32`, `receipt_id: BytesN<32>`, `to: Address`, `amount: i128` | _helper / internal_ |
| `PausedEvent` | `version: u32`, `by: Address` | `pause` |
| `UnpausedEvent` | `version: u32`, `by: Address` | `unpause`, `batch_unpause` |
| `AdminTransferEvent` | `version: u32`, `old_admin: Address`, `new_admin: Address` | `transfer_admin`, `accept_admin` |
| `SetMinDepositEvent` | `version: u32`, `old: i128`, `new: i128` | `set_min_deposit` |
| `SetLockPeriodEvent` | `version: u32`, `old: u32`, `new: u32` | `set_lock_period`, `execute_single_admin_op_internal` |
| `TokenRegisteredEvent` | `version: u32`, `token: Address`, `limit: i128`, `daily_limit: i128` | `register_token` |
| `OperatorDailyLimitSetEvent` | `version: u32`, `operator: Address`, `old: i128`, `new: i128` | `set_operator_daily_limit` |
| `SetLimitEvent` | `version: u32`, `token: Address`, `old: i128`, `new: i128`, `by: Address`, `ledger: u32` | `set_limit`, `execute_single_admin_op_internal` |
| `SlippageEvent` | `version: u32`, `slippage_bps: u32` | `check_slippage` |
| `SlippageThresholdSetEvent` | `version: u32`, `old: u32`, `new: u32` | `set_slippage_threshold`, `execute_single_admin_op_internal` |
| `FeeRecipientSetEvent` | `version: u32`, `old_recipient: Option<Address>`, `new_recipient: Option<Address>` | `set_fee_recipient`, `clear_fee_recipient` |
| `AdminActionQueuedEvent` | `version: u32`, `action_type: Symbol`, `action_id: u64`, `target_ledger: u32` | `queue_admin_action` |
| `AdminActionExecutedEvent` | `version: u32`, `action_id: u64` | `execute_admin_action`, `cancel_admin_action` |
| `SetOperatorEvent` | `version: u32`, `operator: Address`, `active: bool`, `previous_active: bool`, `operator_count: u32`, `by: Address`, `ledger: u32` | `set_operator` |
| `SetMaxOperatorsEvent` | `version: u32`, `previous: u32`, `max_operators: u32`, `active_operators: u32` | `set_max_operators` |
| `DenyAddressEvent` | `version: u32`, `address: Address` | `deny_address` |
| `HeartbeatEvent` | `version: u32`, `operator: Address`, `ledger: u32` | `execute_single_heartbeat` |
| `HeartbeatBatchEvent` | `version: u32`, `total_items: u32`, `success_count: u32`, `failure_count: u32`, `ledger: u32` | `heartbeat_batch` |
| `HeartbeatBatchFailEvent` | `version: u32`, `index: u32`, `total_items: u32` | `heartbeat_batch` |
| `NonceConsumedEvent` | `version: u32`, `scope: Symbol`, `owner: Address`, `new_nonce: u64` | `set_operator`, `validate_and_increment_nonce`, `validate_and_increment_set_limit_nonce`, `validate_and_increment_init_nonce`, `validate_and_increment_fee_withdrawal_nonce` |
| `OperatorPrunedEvent` | `version: u32`, `operator: Address`, `ledger: u32` | `prune_inactive_operators_internal` |
| `FeeWithdrawnEvent` | `version: u32`, `to: Address`, `amount: i128`, `token: Address` | `withdraw_fees`, `withdraw_fees_batch` |
| `FeeVaultReconciledEvent` | `version: u32`, `token: Address`, `vault_ledger: i128`, `on_chain_balance: i128` | `withdraw_fees` |
| `AdminRoleCheckEvent` | `version: u32`, `admin: Address`, `is_operator: bool` | `execute_batch_admin` |
| `RescueEvent` | `version: u32`, `token: Address`, `to: Address`, `amount: i128` | `rescue_token` |
| `QuotaSetEvent` | `version: u32`, `old: i128`, `new: i128` | `set_withdrawal_quota`, `execute_single_admin_op_internal` |
| `QuotaResetEvent` | `version: u32`, `user: Address`, `window_start: u32` | `enforce_withdrawal_quota` |
| `WithdrawalQuotaConsumedEvent` | `version: u32`, `user: Address`, `amount: i128`, `total: i128` | `enforce_withdrawal_quota` |
| `MigrationEvent` | `version: u32`, `cursor: u64`, `migrated_count: u32` | `migrate_escrow` |
| `BatchFailEvent` | `version: u32`, `index: u32`, `total_ops: u32` | `execute_batch_admin` |
| `BatchOkEvent` | `version: u32`, `success_count: u32`, `failure_count: u32`, `total_ops: u32` | `execute_batch_admin` |
| `CircuitBreakerResetEvent` | `version: u32`, `ledger: u32` | `reset_circuit_breaker` |
| `CircuitBreakerTrippedEvent` | `version: u32`, `new_total: i128`, `threshold: i128` | `check_and_update_circuit_breaker` |
| `SetWithdrawOperatorEvent` | `version: u32`, `old: Option<Address>`, `new: Address` | `set_withdraw_operator` |
| `RemoveWithdrawOperatorEvent` | `version: u32` | `remove_withdraw_operator` |
| `DenyRemovedEvent` | `version: u32`, `address: Address` | `remove_denied_address` |
| `UpgradeCancelledEvent` | `version: u32`, `admin: Address`, `wasm_hash: BytesN<32>`, `nonce: u64` | `cancel_upgrade` |
| `UpgradeProposedEvent` | `version: u32`, `wasm_hash: BytesN<32>`, `executable_after: u32` | `propose_upgrade` |
| `UpgradeExecutedEvent` | `version: u32`, `wasm_hash: BytesN<32>` | `execute_upgrade` |
| `MultisigProposedEvent` | `version: u32`, `id: u64`, `proposer: Address` | `propose_multisig_action` |
| `MultisigApprovedEvent` | `version: u32`, `id: u64`, `signer: Address` | `approve_multisig_action` |
| `MultisigRevokedEvent` | `version: u32`, `id: u64`, `signer: Address` | `revoke_multisig_approval` |
| `MultisigExecutedEvent` | `version: u32`, `id: u64` | `execute_multisig_action` |
| `MultisigUpdatedEvent` | `version: u32`, `signers: Vec<Address>`, `threshold: u32` | `execute_single_admin_op_internal` |
| `EmergencyRecoverySetEvent` | `version: u32`, `recovery: Address`, `cap: i128`, `admin: Address` | `set_emergency_recovery` |
| `EmergencyRecoveryEvent` | `version: u32`, `recovery: Address`, `amount: i128`, `admin_last_active: u32`, `triggered_at: u32` | `trigger_emergency_recovery` |
| `InactivityThresholdSetEvent` | `version: u32`, `admin: Address`, `old_threshold: u32`, `new_threshold: u32` | `set_inactivity_threshold` |
| `WithdrawalExpiredEvent` | `version: u32`, `request_id: u64`, `to: Address`, `amount: i128`, `queued_ledger: u32` | `reclaim_expired_withdrawal` |
| `CircuitBreakerAutoResetEvent` | `version: u32`, `tripped_at: u32`, `reset_at: u32` | `check_and_update_circuit_breaker` |
| `LimitMaxCapSetEvent` | `version: u32`, `old: i128`, `new: i128` | `set_limit_max_cap` |
| `FeeWithdrawalBatchNonceEvent` | `version: u32`, `caller: Address`, `new_nonce: u64` | _helper / internal_ |
| `SettingUpdatedEvent` | `version: u32`, `setting: Symbol`, `scope: Option<Address>`, `old: i128`, `new: i128` | `set_cooldown`, `set_withdrawal_cooldown`, `set_anti_sandwich_delay`, `set_fiat_limit`, `set_withdrawal_expiry`, `set_circuit_breaker_threshold`, `set_circuit_breaker_reset_window`, `set_upgrade_delay`, `set_daily_deposit_limit`, `set_max_pending_withdrawals`, `execute_single_admin_op_internal` |
| `OracleSetEvent` | `version: u32`, `old: Option<Address>`, `new: Address` | `set_oracle` |
| `DepositsPausedEvent` | `version: u32`, `by: Address` | `pause_deposits` |
| `DepositsUnpausedEvent` | `version: u32`, `by: Address` | `unpause_deposits` |
| `WithdrawalsPausedEvent` | `version: u32`, `by: Address` | `pause_withdrawals` |
| `WithdrawalsUnpausedEvent` | `version: u32`, `by: Address` | `unpause_withdrawals` |

## Admin setter events: old and new values (schema v2)

Since event schema **v2** (`get_event_version() == 2`, Issue #1682) every admin setter event reports what changed, not only that a setter ran. Indexers and the admin audit log should branch on `version`.

| Setter | Event | `old` / `new` |
|---|---|---|
| `set_min_deposit` | `SetMinDepositEvent` | `i128` (`old` is `1` when never set) |
| `set_limit` | `SetLimitEvent` | `i128`, the token's per-deposit limit |
| `set_lock_period` | `SetLockPeriodEvent` | `u32` (unchanged since v1) |
| `set_withdrawal_quota` | `QuotaSetEvent` | `i128` |
| `set_slippage_threshold` | `SlippageThresholdSetEvent` | `u32`, basis points |
| `set_limit_max_cap` | `LimitMaxCapSetEvent` | `i128` |
| `set_operator_daily_limit` | `OperatorDailyLimitSetEvent` | `i128`, per `operator` |
| `set_withdraw_operator` | `SetWithdrawOperatorEvent` | `Option<Address>` / `Address` |
| `set_oracle` | `OracleSetEvent` | `Option<Address>` / `Address` |
| `set_cooldown`, `set_withdrawal_cooldown`, `set_anti_sandwich_delay`, `set_fiat_limit`, `set_withdrawal_expiry`, `set_circuit_breaker_threshold`, `set_circuit_breaker_reset_window`, `set_upgrade_delay`, `set_daily_deposit_limit`, `set_max_pending_withdrawals` | `SettingUpdatedEvent` | `i128`; `setting` names the parameter (see below) |

Already carried old/new values before v2 and are unchanged: `SetMaxOperatorsEvent` (`previous` / `max_operators`), `InactivityThresholdSetEvent` (`old_threshold` / `new_threshold`), `FeeRecipientSetEvent` (`old_recipient` / `new_recipient`), `SetOperatorEvent` (`previous_active` / `active`).

**Breaking changes in v2.** The single value field of `SetMinDepositEvent` (`min`), `SetLimitEvent` (`limit`), `QuotaSetEvent` (`quota`), `SlippageThresholdSetEvent` (`threshold_bps`), `LimitMaxCapSetEvent` (`cap`), `OperatorDailyLimitSetEvent` (`limit`) and `SetWithdrawOperatorEvent` (`operator`) is replaced by `old` and `new` (`new` holds what the removed field held). Setters that emitted nothing before now emit an event.

**Optional fields.** `Option` fields that are `None` are omitted from the event data map, so a missing `old` on `OracleSetEvent` / `SetWithdrawOperatorEvent` means "no previous value".

**`SettingUpdatedEvent.setting` values.** `cooldown`, `wd_cooldown`, `wd_cd_threshold`, `anti_sandwich`, `fiat_limit`, `wd_expiry`, `cb_threshold`, `cb_reset_window`, `upgrade_delay`, `daily_deposit` (with `scope` = token), `max_pending_wd`. `old` is the stored value, or the setting's default (`0`, or `MIN_UPGRADE_DELAY` for `upgrade_delay`, `DEFAULT_MAX_PENDING_WITHDRAWALS` for `max_pending_wd`) when never written. `set_withdrawal_cooldown` emits two events, one per value.

## Granular pause (Issue #1681)

`pause` / `unpause` keep their meaning of "everything". `pause_deposits` / `unpause_deposits` and `pause_withdrawals` / `unpause_withdrawals` toggle independent flags with their own events. Deposits are blocked when the global **or** deposits flag is set; `withdraw`, `request_withdrawal`, `execute_withdrawal`, `cancel_withdrawal` and `reclaim_expired_withdrawal` are blocked when the global **or** withdrawals flag is set. `unpause` clears only the global flag, and `unpause_deposits` / `unpause_withdrawals` never lift a global pause. Views: `are_deposits_paused`, `are_withdrawals_paused`.
