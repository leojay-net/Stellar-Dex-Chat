# FiatBridge threat model

Scope: the `FiatBridge` Soroban contract in `src/lib.rs`. For reporting vulnerabilities see [SECURITY.md](../../../SECURITY.md); for emitted events see [EVENTS.md](EVENTS.md).

## Assets
- Tokens held by the contract (user deposits, accrued fees).
- Admin and operator authority (limits, pause, token registration, upgrades).
- Withdrawal requests and receipts (integrity of the accounting).

## Actors and trust assumptions
- **Admin** is trusted but can be compromised; sensitive changes go through `queue_admin_action` / `execute_admin_action` with a delay, and ownership moves with `transfer_admin` / `accept_admin`.
- **Operators** are semi-trusted, limited by daily limits and heartbeats (`heartbeat`, `prune_inactive_operators`).
- **Users** are untrusted.
- **Tokens** are assumed to follow the Stellar token interface; unregistered or non-allowlisted tokens are rejected (`register_token`, allowlist functions).

## Threats and mitigations
| Threat | Mitigation | Where |
|---|---|---|
| Compromised admin | Queued actions with delay and cancel window; two-step admin transfer; renounce is queued | `queue_admin_action`, `cancel_admin_action`, `transfer_admin`, `queue_renounce_admin` |
| Malicious or odd token | Token registration, per-token limits, optional allowlist, invariant check after transfers | `register_token`, `set_limit`, `check_invariants` |
| Replay of signed admin calls | Per-admin nonces consumed on use | `check_nonce`, `validate_and_increment_nonce`, `get_*_nonce` |
| Rounding / overflow | Checked arithmetic and limit caps | `math.rs`, `deposit`, `withdraw` |
| Griefing via request-queue growth | Cooldowns, lock period, expiry reclaim of stale requests | `set_cooldown`, `set_withdrawal_cooldown`, `reclaim_expired_withdrawal` |
| Sandwiching around rate changes | Anti-sandwich delay and slippage checks | `set_anti_sandwich_delay`, `check_slippage` |
| Bad actors | Deny list checked on deposit and withdrawal | `deny_address`, `remove_denied_address` |
| Incident response | Pause / unpause, circuit breaker | `pause`, `unpause`, `require_not_paused`, `require_circuit_breaker_clear` |

Tests for these live in `src/test_*.rs` (for example `test_denylist_invariants.rs`, `test_heartbeat_replay.rs`, `test_fee_withdrawal_nonce.rs`).

## Permissionless entrypoints

The five entrypoints below require **no admin or operator auth** from the caller (or at most per-item operator auth inside a batch). Each is analysed for griefing and front-running. Cross-reference the role matrix in [`admin_auth_guide.md`](../admin_auth_guide.md).

### `execute_withdrawal`

**Who can call it:** Anyone who knows a valid withdrawal request ID.

**What they can influence:**
- An attacker can force execution of a queued withdrawal ahead of the natural processing order.
- With `expected_price > 0`, the caller supplies the oracle price assertion; a caller who omits slippage protection (passes `0`) accepts any price, which the contract does not block.
- Partial execution is accepted when `partial == true`; a caller can deliberately execute small partial amounts, increasing the queue entry count and the gas cost of future full executions.

**Mitigations:**
- The recipient is fixed in the withdrawal request at creation time; forcing execution cannot redirect funds.
- The `withdrawal_execution_nonce` consumed per execution prevents replay of the same execution call.
- The lock period (`set_lock_period`) means the caller cannot advance execution past the timelock.
- Circuit breaker (`require_circuit_breaker_clear`) halts the function when the rolling withdrawal volume is exceeded.
- Partial griefing is bounded by the `WithdrawalThreshold` and the queue depth limit.

**Linked issues:** #1925 (heartbeat/circuit-breaker interaction), #1912 (queue head advancement).

---

### `execute_multisig_action`

**Who can call it:** Anyone who knows a valid proposal ID after the required approvals have been collected.

**What they can influence:**
- A caller can race the multisig signers and execute a proposal the moment enough approvals land, potentially before signers intended to execute.
- If a signer changes their mind after approving, a hostile caller can execute before the signer revokes.

**Mitigations:**
- Proposals require `threshold` approvals from the registered signer set (`get_multisig_signers`).
- Each proposal is keyed by a unique salt and can only be executed once (`ProposalAlreadyExecuted`).
- Signers can revoke individual approvals with `revoke_multisig_approval` before execution.
- The proposal payload is hashed and verified at execution time, so the caller cannot alter the action.

---

### `execute_upgrade`

**Who can call it:** Anyone, once the upgrade timelock has expired.

**What they can influence:**
- A caller can trigger the WASM upgrade at any point after `UpgradeReadyAt`; there is no second-party confirmation required at execution time.
- Front-running: a monitor watching the ledger can execute an upgrade immediately after it becomes eligible, before the admin can cancel it.

**Mitigations:**
- Upgrades are proposed by the admin with a mandatory delay (`set_upgrade_timelock`).
- The admin can cancel a pending upgrade with `cancel_upgrade` before it is executed.
- The new WASM hash is committed at proposal time; the caller cannot substitute a different hash.
- Upgrade events (`UpgradeExecutedEvent`) allow off-chain monitoring for unexpected executions.

---

### `trigger_emergency_recovery`

**Who can call it:** Anyone, when emergency recovery conditions are satisfied.

**What they can influence:**
- A caller can initiate an emergency recovery at any time the preconditions are met, potentially forcing a state transition the admin did not yet intend.

**Mitigations:**
- Preconditions are checked strictly in code (e.g. operator set is below minimum, or the contract has been paused beyond a threshold).
- Recovery state transitions are limited to safe, pre-defined paths that do not transfer funds out.
- The admin can resolve the triggering condition before the caller acts (e.g. by adding an operator or unpausing).

---

### `heartbeat_batch`

**Who can call it:** Each item in the batch requires auth from the individual operator named in that item; the outer batch call requires no additional caller auth.

**What they can influence:**
- An attacker cannot heartbeat on behalf of an operator they do not control (each item requires that operator's signature).
- A caller can submit a batch of heartbeats for operators they do control, keeping those operators active while blocking others.

**Mitigations:**
- Per-item `operator.require_auth()` inside `heartbeat_batch` prevents spoofing.
- `prune_inactive_operators_internal` only removes operators that have missed `InactivityThreshold` ledgers without a heartbeat.
- **Known interaction (see issue #1925):** When the circuit breaker is tripped with auto-reset disabled (`reset_window == u32::MAX`), `require_circuit_breaker_clear` at the top of `heartbeat` and `heartbeat_batch` blocks all heartbeats. Operators cannot prove liveness, and `prune_inactive_operators_internal` (run on every `set_operator`) may deactivate them once `InactivityThreshold` passes. The chosen resolution is documented in issue #1925.

---

## Residual risks
- A fully compromised admin that waits out the action delay.
- Tokens that break the standard interface in ways `check_invariants` cannot see.
- Oracle correctness for fiat limits (`set_oracle`, `set_fiat_limit`).
- Partial-execution griefing on `execute_withdrawal` is bounded but not eliminated.
