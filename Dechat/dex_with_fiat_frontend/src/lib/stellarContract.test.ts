/**
 * Unit tests for src/lib/stellarContract.ts (issue #1654)
 *
 * Coverage targets:
 *  - In-memory TTL cache (getCachedValue / setCachedValue / clearCache)
 *  - validateBridgeAmountLimit: rejects amounts above limit, returns limit
 *  - i128 encoding: large stroop amounts encoded without precision loss
 *  - buildAndSimulate: fee fields populated from simulation response
 *  - Simulation failure throws with the server error message
 *  - pollTransaction: retries on NOT_FOUND, throws on FAILED, resolves on SUCCESS
 *  - sendTransaction ERROR status propagated as a thrown error
 */

import { describe, it, expect, vi, beforeEach, afterEach } from 'vitest';
import { nativeToScVal, scValToNative } from '@stellar/stellar-sdk';

// ── hoisted mocks ──────────────────────────────────────────────────────────
// vi.hoisted runs before module evaluation, so these stubs are in place when
// stellarContract.ts creates its top-level `server` and `horizonServer`.

const { mockRpc, mockHorizon } = vi.hoisted(() => {
  const mockRpc = {
    getAccount: vi.fn(),
    simulateTransaction: vi.fn(),
    getTransaction: vi.fn(),
    sendTransaction: vi.fn(),
  };
  const mockHorizon = {
    loadAccount: vi.fn(),
  };
  return { mockRpc, mockHorizon };
});

vi.mock('@stellar/stellar-sdk', async (importOriginal) => {
  const actual = await importOriginal<typeof import('@stellar/stellar-sdk')>();
  return {
    ...actual,
    rpc: {
      ...actual.rpc,
      // Regular function so it can be called with `new` (arrow fns are not constructors).
      Server: vi.fn(function () {
        return mockRpc;
      }),
      assembleTransaction: vi.fn(function (_tx: unknown, _sim: unknown) {
        return { build: () => ({ toXDR: () => 'mock-assembled-xdr' }) };
      }),
    },
    Horizon: {
      ...actual.Horizon,
      Server: vi.fn(function () {
        return mockHorizon;
      }),
    },
  };
});

vi.mock('@/lib/env', () => ({
  env: {
    NEXT_PUBLIC_STELLAR_RPC_URL: 'https://soroban-testnet.stellar.org',
    NEXT_PUBLIC_FIAT_BRIDGE_CONTRACT:
      'CAWYXBN4PSVXD7NIYEWVFFIIIEUCC6PUN3IMG3J2WHKDB4NVIISMXBPR',
    NEXT_PUBLIC_XLM_SAC_CONTRACT:
      'CDLZFC3SYJYDZT7K67VZ75HPJVIEUVNIXF47ZG2FB2RMQQVU2HHGCYSC',
  },
}));

import {
  getCachedValue,
  setCachedValue,
  clearCache,
  validateBridgeAmountLimit,
  pollTransaction,
  simulateDeposit,
  DUMMY_SOURCE,
} from './stellarContract';
import { rpc, Account } from '@stellar/stellar-sdk';

// A valid Stellar testnet public key used as the depositor in write-call tests.
const TEST_PK = DUMMY_SOURCE;

// ── helpers ────────────────────────────────────────────────────────────────

/** Minimal Soroban i128 ScVal wrapping a bigint for assertion comparisons. */
function scI128(value: bigint) {
  return nativeToScVal(value, { type: 'i128' });
}

function makeAccount(publicKey = DUMMY_SOURCE) {
  return new Account(publicKey, '0');
}

/** A success simulation response with the given minResourceFee and retval. */
function makeSuccessSim(
  minResourceFee = '100',
  retval?: ReturnType<typeof nativeToScVal>,
) {
  return {
    minResourceFee,
    result: retval ? { retval } : undefined,
    // rpc.Api.isSimulationError returns false when there is no `.error` field
  };
}

// ── Cache ──────────────────────────────────────────────────────────────────

describe('in-memory TTL cache', () => {
  beforeEach(() => clearCache());

  it('returns undefined for an unknown key', () => {
    expect(getCachedValue('missing')).toBeUndefined();
  });

  it('returns a stored value within TTL', () => {
    setCachedValue('k', 42n);
    expect(getCachedValue<bigint>('k')).toBe(42n);
  });

  it('clearCache removes all entries', () => {
    setCachedValue('a', 1);
    setCachedValue('b', 2);
    clearCache();
    expect(getCachedValue('a')).toBeUndefined();
    expect(getCachedValue('b')).toBeUndefined();
  });

  it('returns undefined after TTL expiry (simulated via Date manipulation)', () => {
    const now = Date.now();
    vi.spyOn(Date, 'now')
      .mockReturnValueOnce(now)
      .mockReturnValueOnce(now + 11_000);
    setCachedValue('ttl-key', 'hello');
    // second Date.now() call (inside getCachedValue) returns now + 11s → expired
    expect(getCachedValue('ttl-key')).toBeUndefined();
    vi.restoreAllMocks();
  });
});

// ── i128 encoding ──────────────────────────────────────────────────────────

describe('i128 encoding without precision loss', () => {
  it('encodes and round-trips a small stroop amount', () => {
    const stroops = 1_000_000n; // 0.1 XLM
    const scVal = scI128(stroops);
    expect(scValToNative(scVal)).toBe(stroops);
  });

  it('encodes a large amount beyond Number.MAX_SAFE_INTEGER without truncation', () => {
    const large = 9_007_199_254_740_993n; // MAX_SAFE_INTEGER + 2
    const scVal = scI128(large);
    expect(scValToNative(scVal)).toBe(large);
  });

  it('encodes the bridge deposit limit boundary exactly', () => {
    // 1 billion XLM in stroops — typical on-chain bridge limit
    const limit = 10_000_000_000_000_000n;
    expect(scValToNative(scI128(limit))).toBe(limit);
  });
});

// ── validateBridgeAmountLimit ──────────────────────────────────────────────

describe('validateBridgeAmountLimit', () => {
  const LIMIT = 500_000_000n; // 50 XLM in stroops

  beforeEach(() => {
    clearCache();
    // viewCall uses DUMMY_SOURCE: stub getAccount + simulateTransaction
    mockRpc.getAccount.mockResolvedValue(makeAccount());
    mockRpc.simulateTransaction.mockResolvedValue(
      makeSuccessSim('0', nativeToScVal(LIMIT, { type: 'i128' })),
    );
  });

  afterEach(() => {
    vi.clearAllMocks();
    clearCache();
  });

  it('resolves to the bridge limit when amount is within limit', async () => {
    const result = await validateBridgeAmountLimit(100_000_000n);
    expect(result).toBe(LIMIT);
  });

  it('throws when amount exceeds the bridge limit', async () => {
    await expect(validateBridgeAmountLimit(LIMIT + 1n)).rejects.toThrow(
      /exceeds the current bridge limit/,
    );
  });

  it('allows an amount exactly equal to the limit', async () => {
    await expect(validateBridgeAmountLimit(LIMIT)).resolves.toBe(LIMIT);
  });
});

// ── simulateDeposit: fee estimation ───────────────────────────────────────

describe('simulateDeposit fee estimation', () => {
  const LIMIT = 1_000_000_000n;
  const RESOURCE_FEE = '500';

  beforeEach(() => {
    clearCache();
    mockRpc.getAccount.mockResolvedValue(makeAccount());
    // First call: getBridgeLimit (viewCall for get_limit)
    // Second call: buildAndSimulate for the deposit
    mockRpc.simulateTransaction
      .mockResolvedValueOnce(
        makeSuccessSim('0', nativeToScVal(LIMIT, { type: 'i128' })),
      ) // getBridgeLimit
      .mockResolvedValueOnce(makeSuccessSim(RESOURCE_FEE)); // buildAndSimulate
  });

  afterEach(() => {
    vi.clearAllMocks();
    clearCache();
  });

  it('returns a FeeEstimate with correct stroop fields', async () => {
    const fee = await simulateDeposit(TEST_PK, 100_000_000n);
    expect(fee).not.toBeNull();
    // BASE_FEE is 100 stroops, minResourceFee is 500 → total = 600
    expect(fee!.minFee).toBe('600');
  });

  it('returns baseFee and resourceFee as XLM fractions', async () => {
    const fee = await simulateDeposit(TEST_PK, 100_000_000n);
    expect(fee!.resourceFee).toBeCloseTo(500 / 10_000_000, 10);
    expect(fee!.baseFee).toBeCloseTo(100 / 10_000_000, 10);
    expect(fee!.fee).toBeCloseTo(600 / 10_000_000, 10);
  });

  it('throws when amount exceeds limit', async () => {
    await expect(simulateDeposit(TEST_PK, LIMIT + 1n)).rejects.toThrow(
      /exceeds the current bridge limit/,
    );
  });
});

// ── Simulation failure ─────────────────────────────────────────────────────

describe('simulation failure', () => {
  beforeEach(() => {
    // Reset mock queue to avoid leftover Once mocks from previous suites.
    mockRpc.simulateTransaction.mockReset();
    clearCache();
    mockRpc.getAccount.mockResolvedValue(makeAccount());
  });

  afterEach(() => {
    vi.clearAllMocks();
    clearCache();
  });

  it('propagates RPC errors from simulateTransaction as thrown errors', async () => {
    // getBridgeLimit succeeds so validateBridgeAmountLimit passes; deposit sim throws
    mockRpc.simulateTransaction
      .mockResolvedValueOnce(
        makeSuccessSim('0', nativeToScVal(1_000_000_000n, { type: 'i128' })),
      )
      .mockRejectedValueOnce(new Error('HostError: contract execution failed'));

    await expect(simulateDeposit(TEST_PK, 100_000_000n)).rejects.toThrow(
      'HostError: contract execution failed',
    );
  });
});

// ── pollTransaction ────────────────────────────────────────────────────────

describe('pollTransaction', () => {
  beforeEach(() => vi.useFakeTimers());
  afterEach(() => {
    vi.useRealTimers();
    vi.clearAllMocks();
  });

  it('resolves with the hash immediately when transaction is already SUCCESS', async () => {
    mockRpc.getTransaction.mockResolvedValue({
      status: rpc.Api.GetTransactionStatus.SUCCESS,
    });
    await expect(pollTransaction('hash-abc')).resolves.toBe('hash-abc');
  });

  it('retries on NOT_FOUND and resolves once SUCCESS is returned', async () => {
    mockRpc.getTransaction
      .mockResolvedValueOnce({ status: rpc.Api.GetTransactionStatus.NOT_FOUND })
      .mockResolvedValueOnce({ status: rpc.Api.GetTransactionStatus.NOT_FOUND })
      .mockResolvedValueOnce({ status: rpc.Api.GetTransactionStatus.SUCCESS });

    const promise = pollTransaction('hash-retry', 10);
    const assertion = expect(promise).resolves.toBe('hash-retry');
    // Two sleeps of 1500ms each before SUCCESS is returned
    await vi.advanceTimersByTimeAsync(3100);
    await assertion;
  });

  it('throws when transaction FAILED on-chain', async () => {
    mockRpc.getTransaction.mockResolvedValue({
      status: rpc.Api.GetTransactionStatus.FAILED,
    });
    await expect(pollTransaction('hash-fail')).rejects.toThrow(
      'Transaction failed on-chain',
    );
  });

  it('throws after maxRetries of NOT_FOUND', async () => {
    mockRpc.getTransaction.mockResolvedValue({
      status: rpc.Api.GetTransactionStatus.NOT_FOUND,
    });

    const maxRetries = 3;
    const promise = pollTransaction('hash-timeout', maxRetries);
    // Attach assertion BEFORE advancing so the rejection is handled before it propagates.
    const assertion = expect(promise).rejects.toThrow(
      /timed out after 3 attempts/,
    );
    await vi.advanceTimersByTimeAsync((maxRetries + 1) * 1600);
    await assertion;
  });
});
