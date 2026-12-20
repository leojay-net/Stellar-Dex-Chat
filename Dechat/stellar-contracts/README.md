# Stellar Contracts

This directory contains the Soroban smart contracts for the Stellar DEX Chat application.

## Contracts

| Contract | Description |
|----------|-------------|
| [FiatBridge](./FIAT_BRIDGE_README.md) | Deposit receipt system, withdrawal queue, oracle-based fiat caps, and timelock admin |

## Documentation

| Guide | Description |
|-------|-------------|
| [docs/REFERENCE.md](./docs/REFERENCE.md) | Comprehensive function-by-function reference for all 142 FiatBridge contract functions |
| [FIAT_BRIDGE_README.md](./FIAT_BRIDGE_README.md) | Full API reference and error code documentation |
| [docs/VERSION_MIGRATION.md](./docs/VERSION_MIGRATION.md) | Event versioning, upgrade mechanism, and migration guides |
| [docs/OVERFLOW_PREVENTION.md](./docs/OVERFLOW_PREVENTION.md) | Overflow-prevention strategies and contributor checklist |
| [docs/INVARIANT_TESTING.md](./docs/INVARIANT_TESTING.md) | Invariant-testing architecture and contributor checklist |

---

## Event schema

`get_event_version()` returns **2**. Since v2 (Issue #1682) every admin setter event carries `old` and `new` values so auditors can see what changed. Setters without a dedicated event emit `SettingUpdatedEvent { setting, scope, old, new }`, and `set_oracle` emits `OracleSetEvent`. v2 replaces the single value field of `SetMinDepositEvent`, `SetLimitEvent`, `QuotaSetEvent`, `SlippageThresholdSetEvent`, `LimitMaxCapSetEvent`, `OperatorDailyLimitSetEvent` and `SetWithdrawOperatorEvent` with `old` / `new`. The full table and migration notes are in [docs/EVENTS.md](./docs/EVENTS.md).

## Token registry, granular pause and withdrawal cap

- `get_registered_tokens(start, limit)` / `get_registered_tokens_count()` enumerate tokens added with `register_token` (up to 50, in registration order; the primary token from `init` is not included).
- `pause_deposits` / `pause_withdrawals` (and their `unpause_*` counterparts) stop one direction while the other keeps working; `pause` still stops both. See [docs/EVENTS.md](./docs/EVENTS.md#granular-pause-issue-1681) for the precedence rules.
- `set_max_pending_withdrawals(max)` caps queued withdrawal requests per recipient (default 20, `0` disables). Requests over the cap fail with `TooManyPendingWithdrawals` (504); execute, cancel and reclaim free a slot.

---

## Architecture Diagram

The diagram below shows the complete **FiatBridge** flow: from a user deposit through receipt issuance, withdrawal queue, and admin operations.

```mermaid
flowchart TD
    subgraph USER["User Path"]
        U([User]) -->|"deposit(from, amount, token, ref)"| V[Validate:\ncooldown · allowlist\ntoken whitelist · amount & fiat limits]
        V -->|pass| TR[Transfer tokens\nfrom → contract]
        TR --> RC[Issue Receipt\n+ increment ReceiptCounter]
        RC --> EV[Emit events:\ndeposit · rcpt_issd]
    end

    subgraph WITHDRAW["Withdrawal Queue"]
        AW([Admin]) -->|"request_withdrawal(to, amount, token)"| RW[WithdrawRequest\nunlock_ledger = now + LockPeriod]
        RW --> WQ[(WithdrawQueue\n storage)]
        WQ -->|"execute_withdrawal(id, partial?)"| CK{ledger ≥\nunlock_ledger?}
        CK -->|No| WL[❌ WithdrawalLocked]
        CK -->|Yes| EW[Transfer tokens\ncontract → recipient]
    end

    subgraph ADMIN["Admin Path"]
        direction TB
        AA([Admin]) -->|"transfer_admin / set_*"| TL[queue_admin_action\nmin delay 48 h]
        TL --> QA[(QueuedAdminAction)]
        QA -->|execute_admin_action| TC{ledger >\ntarget_ledger?}
        TC -->|No| ANR[❌ ActionNotReady]
        TC -->|Yes| EA[Execute action\nRecord LastAdminActionLedger]

        AA -->|set_oracle\nset_fiat_limit| OR[(Oracle\n+ FiatLimit\n storage)]
        AA -->|"withdraw(to, amount, token)"| FWD[Immediate transfer\ncontract → to]
    end

    RC -.->|ReceiptCounter| AW
    OR -.->|validate_fiat_limit| V
```

> **Admin path detail:** `set_operator` and privileged mutations go through `queue_admin_action` with a ≥ 48-hour (`MIN_TIMELOCK_DELAY = 34_560 ledgers`) delay before `execute_admin_action` can be called. Fee accrual (`accrue_fee`) and fee withdrawal (`withdraw_fees`) map to `set_fiat_limit` / `withdraw` respectively.

---

## Development

```bash
# Build
stellar contract build

# Test
cargo test

# Deploy (Testnet)
stellar contract deploy \
    --wasm target/wasm32v1-none/release/stellar_contracts.wasm \
  --network testnet
```

See [FIAT_BRIDGE_README.md](./FIAT_BRIDGE_README.md) for full API reference and error code documentation.
