# Storage Key Reference

One row per `DataKey` variant.  Columns:

| Column | Meaning |
|--------|---------|
| **Tier** | `instance` / `persistent` / `temporary` |
| **Written by** | The entrypoints that set or update this key |
| **Read by** | The entrypoints that query this key |
| **TTL policy** | How the entry's TTL is extended (or the natural expiry for temporary entries) |

---

## Instance-tier keys

Instance storage is shared across the whole contract.  A single extend-TTL call keeps every instance key alive.  All instance keys live and die together.

| Key | Written by | Read by | TTL policy |
|-----|-----------|---------|-----------|
| `Admin` | `init` | Most admin-gated entrypoints | Extended automatically with any contract invocation |
| `PendingAdmin` | `transfer_admin` | `accept_admin` | Extended on every invoke |
| `Paused` | `pause`, `unpause` | Deposit/withdrawal path, `is_paused` | Extended on every invoke |
| `DepositsPaused` | `pause_deposits`, `unpause_deposits` | `deposit` | Extended on every invoke |
| `WithdrawalsPaused` | `pause_withdrawals`, `unpause_withdrawals` | `request_withdrawal` | Extended on every invoke |
| `RegisteredTokens` | `register_token` | `get_registered_tokens` | Extended on every invoke |
| `MaxPendingWithdrawals` | `set_max_pending_withdrawals` | `request_withdrawal` | Extended on every invoke |
| `Token` | `init` | Deposit/withdrawal path | Extended on every invoke |
| `MinDeposit` | `init`, `set_min_deposit` | `deposit` | Extended on every invoke |
| `LockPeriod` | `set_lock_period` | `request_withdrawal` | Extended on every invoke |
| `NextRequestID` | `request_withdrawal` | `request_withdrawal` | Extended on every invoke |
| `WithdrawQueueLen` | `request_withdrawal`, `execute_withdrawal` | Queue management | Extended on every invoke |
| `WithdrawQueueHead` | `request_withdrawal`, `execute_withdrawal` | Queue management | Extended on every invoke |
| `DailyWithdrawLimit` | `set_daily_limit` | `execute_withdrawal` | Extended on every invoke |
| `WindowStart` | `execute_withdrawal` | `execute_withdrawal` | Extended on every invoke |
| `WindowWithdrawn` | `execute_withdrawal` | `execute_withdrawal` | Extended on every invoke |
| `CooldownLedgers` | `set_cooldown` | `request_withdrawal`, `deposit` | Extended on every invoke |
| `WithdrawCooldownLedgers` | `set_withdraw_cooldown` | `request_withdrawal` | Extended on every invoke |
| `WithdrawCooldownThreshold` | `set_withdraw_cooldown` | `request_withdrawal` | Extended on every invoke |
| `WithdrawalExpiryWindow` | `set_withdrawal_expiry_window` | `execute_withdrawal` | Extended on every invoke |
| `NextActionID` | `queue_admin_action` | `execute_admin_action` | Extended on every invoke |
| `LastAdminActionLedger` | `queue_admin_action`, `execute_admin_action` | Admin action validation | Extended on every invoke |
| `InactivityThreshold` | `set_inactivity_threshold` (or `init`) | `prune_inactive_operators_internal` | Extended on every invoke |
| `EmergencyRecoveryAddress` | `set_emergency_recovery` | `trigger_emergency_recovery` | Extended on every invoke |
| `SchemaVersion` | `init`, `execute_upgrade` | Migration guard | Extended on every invoke |
| `Oracle` | `set_oracle` | `execute_withdrawal` | Extended on every invoke |
| `FiatLimit` | `set_fiat_limit` | `execute_withdrawal` | Extended on every invoke |
| `AntiSandwichDelay` | `set_anti_sandwich_delay` | `deposit`, `request_withdrawal` | Extended on every invoke |
| `WithdrawalQuota` | `set_withdrawal_quota` | `execute_withdrawal` | Extended on every invoke |
| `ReceiptCounter` | `deposit` | `deposit` | Extended on every invoke |
| `OperatorCount` | `set_operator`, `remove_operator` | `get_operator_count` | Extended on every invoke |
| `MaxOperators` | `set_max_operators` | `set_operator` | Extended on every invoke |
| `OperatorList` | `set_operator`, `remove_operator` | `get_operators`, `heartbeat_batch` | Extended on every invoke |
| `WithdrawOperator` | `set_withdraw_operator` | `execute_withdrawal` | Extended on every invoke |
| `DeniedCount` | `deny_address`, `undeny_address` | `get_denied_count` | Extended on every invoke |
| `CircuitBreakerThreshold` | `set_circuit_breaker` | `require_circuit_breaker_clear` | Extended on every invoke |
| `CircuitBreakerTripped` | `trip_circuit_breaker`, auto-reset | `require_circuit_breaker_clear` | Extended on every invoke |
| `CircuitBreakerTrippedAt` | `trip_circuit_breaker` | Auto-reset logic | Extended on every invoke |
| `CircuitBreakerResetWindow` | `set_circuit_breaker` | Auto-reset logic | Extended on every invoke |
| `GlobalDailyWithdrawn` | `execute_withdrawal` | `require_circuit_breaker_clear` | Extended on every invoke |
| `UpgradeProposal` | `propose_upgrade` | `execute_upgrade`, `cancel_upgrade` | Extended on every invoke |
| `UpgradeDelay` | `init`, `set_upgrade_delay` | `propose_upgrade` | Extended on every invoke |
| `UpgradeProposalTiming` | `propose_upgrade` | `execute_upgrade` | Extended on every invoke |
| `ContractVersion` | `init`, `execute_upgrade` | `execute_upgrade` (migration guard) | Extended on every invoke |
| `Signers` | `init`, `set_signers` | `execute_multisig_action` | Extended on every invoke |
| `Threshold` | `init`, `set_threshold` | `execute_multisig_action` | Extended on every invoke |
| `NextMultisigID` | `create_multisig_proposal` | `create_multisig_proposal` | Extended on every invoke |
| `SlippageThreshold` | `set_slippage_threshold` | `execute_withdrawal` (batch) | Extended on every invoke |
| `FeeRecipient` | `set_fee_recipient` | `withdraw_fees` | Extended on every invoke |
| `LimitMaxCap` | `set_limit_max_cap` | `set_fiat_limit` | Extended on every invoke |
| `EmergencyRecoveryCap` | `set_emergency_recovery_cap` | `trigger_emergency_recovery` | Extended on every invoke |
| `EscrowStorageVersion` | `deposit` (migration path) | `deposit` | Extended on every invoke |
| `EscrowMigrationCursor` | `deposit` (migration path) | `deposit` | Extended on every invoke |

---

## Persistent-tier keys

Persistent entries survive ledger checkpoints but expire if their TTL is not extended.  Each write extends the TTL to `MAX_ENTRY_LIFETIME`.

| Key | Written by | Read by | TTL policy |
|-----|-----------|---------|-----------|
| `TokenRegistry(Address)` | `init`, `register_token`, `deposit`, `request_withdrawal`, `execute_withdrawal` | Deposit/withdrawal balance accounting | Extended on write; not explicitly extended on read |
| `Receipt(BytesN<32>)` | `deposit` | `get_receipt`, `migrate_escrow` | Extended on write |
| `ReceiptIndex(u64)` | `deposit` | `migrate_escrow` enumeration | Extended on write (temporary in some paths — see note) |
| `EscrowRecord(u64)` | `deposit` (migration path) | `migrate_escrow` | Extended on write |
| `WithdrawQueue(u64)` | `request_withdrawal`, `execute_withdrawal` (partial update) | `execute_withdrawal`, `get_withdrawal_request` | Extended on write |
| `PendingWithdrawals(Address)` | `request_withdrawal`, `execute_withdrawal` | `request_withdrawal` per-user cap check | Extended on write |
| `TokenAllowed(Address, Address)` | `allow_token_for_user`, `disallow_token_for_user` | `deposit` allowlist check | Extended on write |
| `TokenAllowlistEnabled(Address)` | `enable_token_allowlist`, `disable_token_allowlist` | `deposit` | Extended on write |
| `TokenAllowlistIndex(u64)` | `enable_token_allowlist` | `get_allowlisted_tokens` enumeration | Extended on write |
| `TokenAllowlistCount` | `enable_token_allowlist`, `disable_token_allowlist` | `get_allowlisted_tokens` | Extended on write |
| `TokenAllowlistEnabledIndex(u64)` | `enable_token_allowlist`, `disable_token_allowlist` | Enumeration | Extended on write |
| `TokenAllowlistEnabledCount` | `enable_token_allowlist`, `disable_token_allowlist` | Enumeration | Extended on write |
| `TokenAllowlistEnabledSlot(Address)` | `enable_token_allowlist` | `disable_token_allowlist` (in-place update) | Extended on write |
| `Denied(Address)` | `deny_address`, `undeny_address` | `deposit`, `request_withdrawal` | Extended on write |
| `DeniedIndex(u64)` | `deny_address` | `get_denied_addresses` enumeration | Extended on write |
| `FeeVault(Address)` | `deposit` (fee accumulation) | `withdraw_fees` | Extended on write |
| `Operator(Address)` | `set_operator`, `remove_operator` | Operator lookup | Extended on write |
| `OperatorHeartbeat(Address)` | `heartbeat`, `heartbeat_batch` | `prune_inactive_operators_internal` | Extended on write |
| `OperatorActivatedAt(Address)` | `set_operator` | Operator lookup | Extended on write |
| `OperatorNonce(Address)` | `heartbeat`, `heartbeat_batch` | Anti-replay | Extended on write |
| `OperatorDailyLimit(Address)` | `set_operator_daily_limit` | `execute_withdrawal` | Extended on write |
| `OperatorDailyVolume(Address)` | `execute_withdrawal` | `execute_withdrawal` | Extended on write |
| `QueuedAdminAction(u64)` | `queue_admin_action` | `execute_admin_action`, `cancel_admin_action` | Extended on write |
| `MultisigProposal(u64)` | `create_multisig_proposal`, `approve_multisig`, `revoke_multisig_approval` | `execute_multisig_action` | Extended on write |
| `UserDeposited(Address)` | `deposit` | Lifetime-total read (pre-migration) | Extended on write |
| `UserAvailableBalance(Address, Address)` | `deposit`, `request_withdrawal`, `execute_withdrawal` | Balance accounting | Extended on write |
| `UserDailyVolume(Address)` | `execute_withdrawal` | Daily limit check | Extended on write |
| `UserDailyDeposit(Address, Address)` | `deposit` | Per-user deposit rate limit | Extended on write |
| `UserDailyWithdrawal(Address)` | `execute_withdrawal` | Per-user withdrawal rate limit | Extended on write |
| `TierQueueHead(u32)` | `request_withdrawal`, `execute_withdrawal` | Tier-ordered queue processing | Extended on write |
| `TierQueueLen(u32)` | `request_withdrawal`, `execute_withdrawal` | Tier-ordered queue processing | Extended on write |
| `DeployConfigHash` | `init` | `verify_deploy_config` | Extended on write |
| `PendingRenounceLedger` | `initiate_renounce` | `confirm_renounce` | Extended on write |
| `WithdrawalExecutionNonce(Address)` | `execute_withdrawal` | `execute_withdrawal` (replay guard) | Extended on write |

---

## Temporary-tier keys

Temporary entries are automatically pruned by the ledger when their TTL reaches zero.  They are suitable for short-lived state that the contract can reconstruct or invalidate when absent.

| Key | Written by | Read by | TTL policy |
|-----|-----------|---------|-----------|
| `LastDeposit(Address)` | `deposit` | `deposit` (cooldown check) | Explicitly extended with `extend_ttl` to `CooldownLedgers`; absent entry = no cooldown in effect |
| `LastLargeDeposit(Address)` | `deposit` (when deposit exceeds `WithdrawCooldownThreshold`) | `request_withdrawal` | Extended on write to `WithdrawCooldownLedgers`; explicitly extended after read; absent = no large-deposit cooldown |
| `ReceiptIndex(u64)` | `deposit` | `migrate_escrow` | Written to temporary storage (short enumeration window); expires naturally |
| `UserDailyVolume(Address)` (temporary path) | `execute_withdrawal` | `execute_withdrawal` | Written with TTL equal to the rolling daily window; resets automatically at window boundary |

> **Note on `ReceiptIndex`:** Some code paths write this key to `temporary` storage (enumeration during migration), while the base path keeps it in `persistent`.  Code reading `ReceiptIndex` should handle the absent-key case gracefully.

---

## Nonce keys (instance-tier)

These keys guard against replay of one-time off-chain authorisations.  They are always instance-tier and monotonically increase on use.

| Key | Protects |
|-----|---------|
| `SetOperatorNonce(Address)` | `set_operator` calls signed by the admin off-chain |
| `SetLimitNonce(Address)` | `set_fiat_limit` calls signed by the admin |
| `InitNonce(Address)` | `init` replay guard |
| `FeeWithdrawalNonceByCaller(Address)` | `withdraw_fees` replay guard |
| `UpgradeCancellationNonce(Address)` | `cancel_upgrade` replay guard |
