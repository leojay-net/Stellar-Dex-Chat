# FiatBridge Contract

A Soroban smart contract implementing a fiat-to-crypto bridge with deposit receipts, withdrawal queues, daily volume limits, oracle-based fiat caps, and a timelock admin system.

---

## Architecture Diagram

The diagram below illustrates the complete flow through the contract, split into the **user path** and the **admin path**.

```mermaid
flowchart TD
    subgraph USER["User Path"]
        U1([User]) -->|"deposit(from, amount, token, reference)"| D1[Validate:\ncooldown · allowlist\ntoken whitelist · limits]
        D1 -->|pass| D2[Transfer tokens → contract]
        D2 --> D3[Emit Receipt + ReceiptIndex]
        D3 --> D4[(Storage:\nReceipt\nReceiptCounter\nUserDeposited\nTokenRegistry)]
    end

    subgraph WITHDRAW["Withdrawal Queue Path"]
        W1([Admin]) -->|"request_withdrawal(to, amount, token)"| W2[Create WithdrawRequest\nwith unlock_ledger]
        W2 --> W3[(Storage:\nWithdrawQueue(id))]
        W3 -->|"execute_withdrawal(id, partial?)"| W4{ledger ≥\nunlock_ledger?}
        W4 -->|No| W5[❌ WithdrawalLocked]
        W4 -->|Yes| W6[Transfer tokens → recipient]
        W3 -->|"reclaim_expired_withdrawal(id)"| WE1{ledger >\nunlock_ledger +\nexpiry_window?}
        WE1 -->|No| WE2[❌ WithdrawalLocked]
        WE1 -->|Yes| WE3[Remove request; credit amount\nto UserAvailableBalance — no transfer]
    end

    subgraph ADMIN["Admin Path"]
        A1([Admin]) -->|set_operator / transfer_admin| A2[queue_admin_action\nwith ≥48h delay]
        A2 --> A3[(QueuedAdminAction)]
        A3 -->|execute_admin_action| A4{ledger >\ntarget_ledger?}
        A4 -->|No| A5[❌ ActionNotReady]
        A4 -->|Yes| A6[Execute & record LastAdminActionLedger]

        A1 -->|accrue_fee| AF1[set_fiat_limit\nset_oracle]
        A1 -->|withdraw_fees| WF1["withdraw(to, amount, token)"]
    end

    D4 -.->|ReceiptCounter| W1
```

---

## Circuit Breaker

The FiatBridge uses a **global rolling withdrawal circuit breaker** as a last-resort safety stop for withdrawal flows.

### What it watches

- Every `withdraw`, `request_withdrawal`, and `execute_withdrawal` call contributes to a shared rolling withdrawal total.
- The total is tracked in `GlobalDailyWithdrawn { amount, window_start }`.
- The default evaluation window is 24 hours (`WINDOW_LEDGERS`).

### When it trips

- Admin configures the breaker with `set_circuit_breaker_threshold(threshold)`.
- A threshold of `0` disables the breaker entirely.
- If a withdrawal would push the rolling total **above** the configured threshold, that withdrawal is rejected and the contract marks the breaker as tripped.
- The contract emits `CircuitBreakerTrippedEvent { new_total, threshold }` and stores the trip ledger in `CircuitBreakerTrippedAt`.

### What gets blocked

While the breaker is active, the contract refuses high-sensitivity operations that would otherwise continue withdrawal processing, including:

- `withdraw`
- `request_withdrawal`
- `execute_withdrawal`
- `heartbeat`
- `get_receipt_by_index`
- selected admin mutations such as `set_limit`

### How reset works

- Admin can clear it manually with `reset_circuit_breaker()`.
- Admin can configure auto-reset behavior with `set_circuit_breaker_reset_window(ledgers)`.
- `0` means "use the default 48-hour window" (`CIRCUIT_BREAKER_RESET_LEDGERS`).
- `u32::MAX` disables auto-reset entirely.
- On auto-reset, the breaker clears and the rolling withdrawal window is restarted, and the contract emits `CircuitBreakerAutoResetEvent { tripped_at, reset_at }`.

### Operational guidance

- Use the breaker as a **system-wide safety rail**, not as a user-specific rate limiter.
- Keep the threshold high enough to tolerate normal batched withdrawals but low enough to catch runaway operator or automation behavior.
- If the breaker trips unexpectedly, inspect recent withdrawal and heartbeat activity before manually resetting it.
## Admin Authentication Architecture

Admin privileges in the FiatBridge are strictly tied to the on-chain state. The architecture ensures that no front-end spoofing or bypassed routing can escalate privileges.

1. **Root of Trust**: The admin address is established during `init` and stored directly in the contract's instance storage (`DataKey::Admin`).
2. **Authorization**: Any administrative operation (e.g., `withdraw`, `set_limit`) requires a cryptographic signature matching the stored admin address. This is enforced by `require_auth` at the Soroban SDK level.
3. **Frontend Integration**: The Next.js frontend fetches the true admin address by calling `get_admin()` directly on the smart contract before displaying admin UI components or authorizing admin routes. 

---

## State Lifetime & Storage TTL Policy

Soroban utilizes a state archival model where storage entries must have their Time-To-Live (TTL) periodically extended to prevent archival. The FiatBridge implements an automated TTL extension policy across all critical hot paths to guarantee uninterrupted operational availability.

### Storage Tiers & Configuration Constants

The contract uses standard TTL extension bounds:
- **`MIN_TTL`**: `518,400` ledgers (~30 days at ~5 seconds per ledger).
- **`MAX_TTL`**: `535,680` ledgers (~31 days at ~5 seconds per ledger).

Whenever an entry's remaining lifetime falls below `MIN_TTL`, interacting with it on any supported hot path automatically extends its TTL out to `MAX_TTL`.

### Monitored Persistent Storage Keys & Hot Paths

| Key Pattern | Description | Auto-Extension Hot Paths |
|---|---|---|
| `DataKey::TokenRegistry(Address)` | Whitelisted token configurations, caps, and liability counters | `init`, `deposit`, `withdraw`, `request_withdrawal`, `execute_withdrawal`, `set_limit`, `release_liability`, `get_accrued_fees`, `get_accrued_fees_authenticated`, `trigger_emergency_recovery` |
| `DataKey::WithdrawQueue(u64)` | Active queued withdrawal requests awaiting timelock maturity | `request_withdrawal`, `execute_withdrawal` (partial or full fulfillment), `get_withdrawal_request` |
| `DataKey::Denied(Address)` & `DeniedIndex(u64)` | Sanctioned/denied account addresses and enumeration indexes | `deny_address`, `is_denied`, `reject_if_denied`, `get_denied_addresses` |
| `DataKey::FeeVault(Address)` | Accrued protocol fee balance accumulators | `accrue_fee`, `withdraw_fees`, `withdraw_fees_batch`, `get_accrued_fees`, `get_accrued_fees_authenticated` |

Instance storage (such as contract configuration, admin, paused state, and limits) is extended alongside contract execution to preserve core protocol parameters.

---

## Multisig Governance & Signer Rotation Policy

The FiatBridge incorporates an on-chain multisig governance module for critical administrative actions.

### Signer Rotation & Threshold Updates

- Signer sets and signature thresholds are updated via the `update_multisig` governance action.
- **Strict Multisig Gate**: Signer rotation and threshold updates cannot be executed directly or through single-admin batch operations (`execute_batch_admin`); they are strictly executable only through an approved multisig proposal (`execute_multisig_action`).
- **Validation Invariants**:
  - `signers.len() > 0` and `signers.len() <= MAX_SIGNERS` (20 signers maximum).
  - `1 <= threshold <= signers.len()`.
  - Signer addresses must be unique (no duplicates allowed).

### Approval Recount at Execution

- **Dynamic Recounting**: When `execute_multisig_action` is invoked, approvals are dynamically recounted against the currently active signer set stored in `DataKey::Signers`.
- **Signer Revocation / Removal Impact**: If a signer approved an open proposal and was subsequently rotated out (removed) before execution, their approval is no longer counted toward the threshold.
- **Threshold Enforcement**: If the number of remaining valid approvals from currently active signers is less than the current threshold, execution fails with `Error::ThresholdNotMet`. Additional approvals from active signers must be submitted before execution can proceed.

---

## Error Code Reference

All errors are returned as `Result<_, Error>` variants. The contract uses a flat numbering scheme starting at 1.

| Code | Variant | Series | Description | Returned By |
|------|---------|--------|-------------|-------------|
| 1 | `NotInitialized` | Initialization | Contract has not been initialized (no admin set) | `withdraw`, `request_withdrawal`, `cancel_withdrawal`, `set_limit`, `set_cooldown`, `set_lock_period`, `transfer_admin`, `set_oracle`, `set_fiat_limit`, `queue_admin_action`, `execute_admin_action`, all view fns |
| 103 | `InternalError` | Initialization | Internal contract error (e.g. integer overflow) | `deposit`, `request_withdrawal`, `execute_withdrawal` |
| 2 | `AlreadyInitialized` | Initialization | `init` was called on a contract already initialized | `init` |
| 3 | `Unauthorized` | Auth | Caller is not the contract admin | (reserved; auth enforced via `require_auth`) |
| 4 | `ZeroAmount` | Amount Validation | Amount is ≤ 0, or `init` called with `limit ≤ 0` | `init`, `deposit`, `withdraw`, `request_withdrawal`, `execute_withdrawal` |
| 5 | `ExceedsLimit` | Amount Validation | Deposit amount exceeds per-token deposit limit | `deposit` |
| 6 | `InsufficientFunds` | Amount Validation | Contract balance is too low to fulfill the withdrawal | `withdraw`, `execute_withdrawal` |
| 7 | `WithdrawalLocked` | Withdrawal | Withdrawal request has not yet reached its unlock ledger | `execute_withdrawal` |
| 8 | `RequestNotFound` | Withdrawal | No withdrawal request exists for the given ID | `execute_withdrawal`, `cancel_withdrawal` |
| 9 | `TokenNotWhitelisted` | Token | Token address has no entry in the token registry | `deposit`, `set_limit` |
| 10 | `ReferenceTooLong` | Input Validation | Reference bytes exceed `MAX_REFERENCE_LEN` (64 bytes) | `deposit` |
| 11 | `DailyLimitExceeded` | Rate Limiting | User's per-token daily deposit accumulator has exceeded the configured limit | `deposit` (via `enforce_daily_deposit_limit`) |
| 12 | `CooldownActive` | Rate Limiting | User deposited too recently; cooldown period has not elapsed | `deposit` |
| 13 | `NotAllowed` | Access Control | Allowlist is enabled and caller is not on it | `deposit` |
| 14 | `OracleNotSet` | Oracle | Oracle address is not configured, or oracle returned a non-positive price | `deposit` (via `validate_fiat_limit`) |
| 15 | `ExceedsFiatLimit` | Oracle | Deposit would push user's 24-hour USD volume above the fiat cap | `deposit` (via `validate_fiat_limit`) |
| 16 | `NoPendingAdmin` | Admin Transfer | `accept_admin` called but no pending admin was set | `accept_admin` |
| 17 | `ActionNotReady` | Timelock | Timelock delay is less than `MIN_TIMELOCK_DELAY`, or execution attempted before `target_ledger` | `queue_admin_action`, `execute_admin_action` |
| 18 | `ActionNotQueued` | Timelock | No queued admin action exists for the given ID | `execute_admin_action` |
| 19 | `NoEmergencyRecoveryAddress` | Emergency | Emergency recovery address has not been set | (reserved for emergency recovery flow) |
| 20 | `InactivityThresholdNotReached` | Emergency | Admin inactivity period has not yet elapsed | (reserved for inactivity-triggered recovery) |
| 21 | `InvalidRecipient` | Withdrawal | Recipient address failed validation | (reserved for future recipient checks) |

### Error Series Summary

| Series | Code Range | Domain |
|--------|-----------|--------|
| Initialization | 1–2 | Contract lifecycle |
| Auth | 3 | Authorization |
| Amount Validation | 4–6 | Amount checks |
| Withdrawal | 7–8 | Queue management |
| Token | 9 | Whitelist |
| Input Validation | 10 | Byte constraints |
| Rate Limiting | 11–12 | Deposit throttling |
| Access Control | 13 | Allowlist |
| Oracle | 14–15 | Price oracle / fiat limit |
| Admin Transfer | 16 | Two-step admin handover |
| Timelock | 17–18 | Admin action queue |
| Emergency | 19–20 | Inactivity recovery |
| Future / Reserved | 21 | Planned extensions |

---

## CI Doc-Check

A GitHub Actions step validates that the error table stays in sync with the contract source. Add the following to your CI workflow:

```yaml
- name: Check error code docs are up-to-date
  run: |
    # Extract error variant count from lib.rs
    CONTRACT_ERRORS=$(grep -c '= [0-9]\+,' stellar-contracts/src/lib.rs)
    # Extract row count in the error table (lines starting with | followed by a digit)
    DOC_ERRORS=$(grep -cP '^\| \d+' stellar-contracts/FIAT_BRIDGE_README.md)
    echo "Contract errors: $CONTRACT_ERRORS, Documented errors: $DOC_ERRORS"
    if [ "$CONTRACT_ERRORS" != "$DOC_ERRORS" ]; then
      echo "ERROR: Error code count mismatch. Update FIAT_BRIDGE_README.md"
      exit 1
    fi
```

---

## Public Functions

| Function | Auth | Description |
|----------|------|-------------|
| `init(admin, token, limit)` | — | Initialize the contract |
| `deposit(from, amount, token, reference)` | `from` | Deposit tokens and receive a receipt |
| `withdraw(to, amount, token)` | admin | Immediate admin withdrawal |
| `request_withdrawal(to, amount, token)` | admin | Queue a time-locked withdrawal |
| `execute_withdrawal(id, partial?)` | — | Execute a queued withdrawal after unlock |
| `cancel_withdrawal(id)` | admin | Cancel a queued withdrawal |
| `reclaim_expired_withdrawal(id)` | admin | Remove an expired queued withdrawal and credit the amount back to the user's available balance — no token transfer occurs |
| `set_limit(token, limit)` | admin | Update per-token deposit limit |
| `set_limit_max_cap(max_cap)` | admin | Set the global ceiling for future per-token liability limits |
| `get_set_limit_max_cap()` | — | Read the current global per-token limit ceiling |
| `set_daily_deposit_limit(token, limit_per_day)` | admin | Set per-token 24-hour rolling-window deposit limit for users |
| `register_token(token, limit, daily_limit)` | admin | Register an additional token (see [Token lifecycle](#token-lifecycle)) |
| `get_token_config(token)` | — | Read a token's limits and accounting totals (`None` if unregistered) |
| `set_slippage_threshold(threshold_bps)` | admin | Cap the `max_slippage` callers may pass to `deposit` / `execute_withdrawal` (0 = no cap) |
| `set_operator_daily_limit(operator, limit)` | admin | Cap the operator's rolling 24h `withdraw` volume (0 = no cap) |
| `set_cooldown(ledgers)` | admin | Set per-user deposit cooldown |
| `transfer_admin(new_admin)` | admin | Initiate two-step admin transfer |
| `accept_admin()` | pending admin | Complete admin transfer |
| `set_operator(operator, active)` | admin | Grant or revoke operator role (with timelock role check) |
| `queue_renounce_admin()` | admin | Queue irreversible admin renounce under timelock |
| `execute_renounce_admin()` | admin | Complete admin renounce after timelock elapses |
| `set_oracle(oracle)` | admin | Set oracle contract address |
| `set_fiat_limit(limit_usd_cents)` | admin | Set daily USD fiat limit |
| `queue_admin_action(type, payload, delay)` | admin | Queue a timelocked admin action |
| `execute_admin_action(id)` | admin | Execute a matured admin action |
| `set_token_allowlist_enabled(token, enabled)` | admin | Enable/disable allowlist for a specific token |
| `add_token_allowlist(token, address)` | admin | Add address to token-specific allowlist |
| `remove_token_allowlist(token, address)` | admin | Remove address from token-specific allowlist |
| `get_daily_deposit_record(user)` | — | Get 24h fiat deposit volume for a user |

---

## Token lifecycle

The bridge keeps one `TokenConfig` per token under `TokenRegistry(token)`:
per-deposit `limit`, per-user `daily_deposit_limit`, and the
`total_deposited` / `total_withdrawn` / `total_liabilities` accumulators.

1. **Primary token** – `init(admin, token, limit, …)` registers the primary
   token (daily limit `0`, i.e. disabled). It is also stored as `Token` and is
   the token reported by `get_limit`, `get_total_deposited`,
   `get_total_withdrawn`, `get_total_liabilities` and `get_config_snapshot`.
2. **Additional tokens** – the admin calls
   `register_token(token, limit, daily_limit)`. `limit` must be `> 0` and within
   `set_limit_max_cap`; `daily_limit` must be `0` (disabled) or `≤ limit`. A token
   that is already registered (including the primary token) is rejected with
   `TokenAlreadyRegistered` (320). A `TokenRegisteredEvent` is emitted.
3. **Use** – a registered token can be passed as `token` to `deposit`,
   `request_withdrawal` and `withdraw`, and to `withdraw_fees_batch`. Its
   accounting is isolated: deposits and withdrawals of one token never touch
   another token's `TokenConfig`, and the solvency invariant is checked per token.
   Per-token allowlists (`set_token_allowlist_enabled`, `add_token_allowlist`)
   apply to it as to the primary token.
4. **Configuration** – `set_limit(token, …)` and
   `set_daily_deposit_limit(token, …)` update an existing entry.
   `get_token_config(token)` returns its current `TokenConfig`, or `None` if the
   token is not registered.
5. **Protection** – `rescue_token` refuses any registered token
   (`RescueForbidden`), so deposited user funds can never be swept out as
   "stray" tokens. There is no deregistration entrypoint.

---

## Supporting additional tokens

This section walks an operator through the full workflow for adding a second token to a live deployment.

### Step 1 — Register the token

```bash
stellar contract invoke \
  --id $CONTRACT_ID \
  --source-account $ADMIN_SECRET \
  -- register_token \
  --token $TOKEN_B_ADDRESS \
  --limit 1000000000 \
  --daily_limit 100000000
```

- `limit` is the maximum total deposited at any one time for token B (must be `> 0` and within `set_limit_max_cap`).
- `daily_limit` is the per-user rolling-24-hour cap; pass `0` to disable.
- The contract emits `TokenRegisteredEvent` on success and returns `TokenAlreadyRegistered` if the token is already in the registry.

### Step 2 — Optionally enable the per-token allowlist

```bash
# Enable allowlist enforcement for token B
stellar contract invoke --id $CONTRACT_ID --source-account $ADMIN_SECRET \
  -- set_token_allowlist_enabled --token $TOKEN_B_ADDRESS --enabled true

# Permit a specific depositor
stellar contract invoke --id $CONTRACT_ID --source-account $ADMIN_SECRET \
  -- add_token_allowlist --token $TOKEN_B_ADDRESS --address $USER_ADDRESS
```

### Step 3 — Adjust limits after deployment

```bash
# Update the deposit cap
stellar contract invoke --id $CONTRACT_ID --source-account $ADMIN_SECRET \
  -- set_limit --token $TOKEN_B_ADDRESS --limit 2000000000

# Update the daily per-user limit
stellar contract invoke --id $CONTRACT_ID --source-account $ADMIN_SECRET \
  -- set_daily_deposit_limit --token $TOKEN_B_ADDRESS --limit_per_day 200000000
```

### Views that take a token argument (per-token)

| Function | Description |
|---|---|
| `get_token_config(token)` | Full `TokenConfig` for the given token |
| `get_user_available_balance(user, token)` | User's current available balance for that token |
| `get_accrued_fees(token)` | Accrued protocol fees for that token |
| `deposit(from, amount, token, …)` | Deposit using any registered token |
| `withdraw(to, amount, token)` | Withdraw using any registered token |
| `get_daily_deposit_record(user)` | Per-user daily volume (token-scoped internally) |

### Views that report the **primary token only**

The following views are **primary-token only** — they read from the `Token` key, not from an arbitrary `TokenRegistry` entry. Pass the primary token address explicitly when you need the same data for a secondary token.

| Function | Returns for |
|---|---|
| `get_limit()` | Primary token |
| `get_total_deposited()` | Primary token |
| `get_total_withdrawn()` | Primary token |
| `get_total_liabilities()` | Primary token |
| `get_config_snapshot()` | Primary token |

### Fee withdrawal per token

Fees accrue in `DataKey::FeeVault(token_address)`, one accumulator per token. To withdraw:

```bash
# Single token
stellar contract invoke --id $CONTRACT_ID --source-account $ADMIN_SECRET \
  -- withdraw_fees --to $FEE_RECIPIENT --token $TOKEN_B_ADDRESS

# Batch (all tokens in one call)
stellar contract invoke --id $CONTRACT_ID --source-account $ADMIN_SECRET \
  -- withdraw_fees_batch --to $FEE_RECIPIENT \
  --tokens '["'$TOKEN_A_ADDRESS'","'$TOKEN_B_ADDRESS'"]'
```

### Rescue protection

`rescue_token` is intended only for tokens accidentally sent to the contract address. It **always fails** (`RescueForbidden`) when called with any token that is in the registry, whether primary or secondary. This guarantees that an operator cannot sweep deposited user funds by calling `rescue_token` on a registered asset.

---

# FiatBridge Contract — Integrator Reference

## Receipt IDs

### Current Type: `BytesN<32>`

Receipt IDs are deterministic **32-byte SHA-256 hashes**, not sequential `u64` integers.

#### Derivation

The contract derives each receipt ID by hashing a struct that combines the
depositor address, token address, amount, memo hash, and a monotonically
increasing per-contract `ReceiptCounter`:

```rust
// DataKey::ReceiptCounter tracks the next counter value (u64)
// DataKey::ReceiptIndex(counter) maps counter → BytesN<32> receipt hash
// DataKey::Receipt(BytesN<32>) stores the full Receipt struct
```

#### Reading a receipt ID from the `rcpt_issd` event (TypeScript)

```ts
import { Contract, SorobanRpc, xdr } from "@stellar/stellar-sdk";

const server = new SorobanRpc.Server("https://soroban-testnet.stellar.org");

// Fetch the transaction's result metadata and scan contract events
const txMeta = await server.getTransaction(txHash);

for (const event of txMeta.resultMetaXdr.v3().sorobanMeta()?.events() ?? []) {
  const topics = event.body().v0().topics();
  const eventName = topics[0].sym().toString(); // "rcpt_issd"

  if (eventName === "rcpt_issd") {
    // event data is a BytesN<32> — hex-encode it for storage / display
    const receiptIdBytes: Buffer = Buffer.from(
      event.body().v0().data().bytes()
    );
    const receiptIdHex = receiptIdBytes.toString("hex");
    console.log("Receipt ID:", receiptIdHex);
    // e.g. "a3f1c8...64d2" (64 hex chars = 32 bytes)
  }
}
```

### `ReceiptIndex` enumeration

The contract maintains a `ReceiptIndex(u64)` mapping so receipts can be
iterated by sequential position without knowing the hash in advance:

```ts
// Query receipt by index position (0-based)
const receiptHash: string = await contract.get_receipt_by_index({ index: 0n });

// Total number of receipts issued
const count: bigint = await contract.get_receipt_counter();
```

> Note: `get_receipt_by_index` distinguishes between an out-of-range index
> (`ReceiptIndexOutOfBounds`) and a stale or expired receipt reference
> (`ReceiptNotFound`). Queries also emit a `ReceiptQueryEvent` for
> off-chain auditability.

---

## Migration Notes for Integrators

### Upgrading from `u64` receipt IDs

Previous versions of this contract used a plain `u64` counter as the receipt
ID. If you stored receipt IDs from an older deployment, re-index them as
follows:

| Old field | New field | Notes |
|-----------|-----------|-------|
| `receipt_id: u64` | `receipt_id: BytesN<32>` | 32-byte SHA-256 hash |
| Direct equality check (`id == 5`) | Hash comparison or index lookup | Use `ReceiptIndex(5)` to map counter → hash |

#### Storage key changes

```
Before:  DataKey::Receipt(u64)
After:   DataKey::Receipt(BytesN<32>)
         DataKey::ReceiptIndex(u64)   ← new: counter → hash mapping
         DataKey::ReceiptCounter      ← new: next counter value
```

#### Event payload changes

```
Before:  rcpt_issd data = u64
After:   rcpt_issd data = BytesN<32>
```

Update any event indexers that cast the `rcpt_issd` data field to `u64` to
instead treat it as a 32-byte buffer and hex-encode it for storage.
