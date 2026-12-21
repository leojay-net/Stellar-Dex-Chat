import { ReconciliationRecord } from '../types';

export interface AdminMetrics {
  bridgeBalance: bigint | null;
  totalDeposited: bigint | null;
  pendingPayouts: number;
  failedPayouts: number;
}

/**
 * Single source of truth for `ConversionResult` fixtures. When the type gains a
 * required field, add its default here and every test keeps compiling.
 */
function makeConversionResult(
  overrides: Partial<ConversionResult> = {},
): ConversionResult {
  return {
    displayText: '100 XLM ≈ $12.40 USD',
    originalAmount: 100,
    originalCurrency: 'XLM',
    fiatAmount: 12.4,
    fiatCurrency: 'USD',
    isLoading: false,
    hasError: false,
    isStale: false,
    forceRefresh: vi.fn().mockResolvedValue(undefined),
    ...overrides,
  };
}

// Mock the hook
vi.mock('@/hooks/useCurrencyConversion', () => ({
  useCurrencyConversion: vi.fn(
    (amount: number | null | undefined, asset = 'XLM'): ConversionResult =>
      makeConversionResult({
        displayText: amount ? `${amount} ${asset} ≈ $12.40 USD` : '',
        originalAmount: amount ?? 0,
        originalCurrency: asset,
      }),
  ),
}));

/**
 * Aggregates payout status metrics from reconciliation records
 */
export function aggregatePayoutMetrics(records: ReconciliationRecord[]) {
  return {
    pendingPayouts: records.filter(
      (r) => r.payoutStatus === 'pending' || r.status === 'unmatched',
    ).length,
    failedPayouts: records.filter(
      (r) => r.payoutStatus === 'failed' || r.status === 'error',
    ).length,
  };
}

/**
 * Hook or helper could be added here if needed,
 * but for now we'll use base logic in the components.
 */
