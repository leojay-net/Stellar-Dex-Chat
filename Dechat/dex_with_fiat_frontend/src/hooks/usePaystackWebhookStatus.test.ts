import { renderHook } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { usePaystackWebhookStatus } from './usePaystackWebhookStatus';

// ── Mocks ─────────────────────────────────────────────────────────────────────

const addToast = vi.fn();
vi.mock('@/hooks/useToast', () => ({
  useToast: () => ({ addToast }),
}));

vi.mock('@/lib/clientSession', () => ({
  getOrCreateClientSessionId: () => 'test-session-id',
}));

vi.mock('@/lib/chatTelemetry', () => ({
  chatTelemetry: { paymentStatus: vi.fn() },
}));

// ── Fake EventSource ──────────────────────────────────────────────────────────

type MessageHandler = (event: MessageEvent) => void;
type ErrorHandler = () => void;

interface FakeEventSource {
  url: string;
  onmessage: MessageHandler | null;
  onerror: ErrorHandler | null;
  close: ReturnType<typeof vi.fn>;
  emit: (data: object) => void;
  triggerError: () => void;
}

let fakeEventSource: FakeEventSource;

class MockEventSource {
  onmessage: MessageHandler | null = null;
  onerror: ErrorHandler | null = null;
  close = vi.fn();

  constructor(public url: string) {
    fakeEventSource = this as FakeEventSource;
  }

  emit(data: object) {
    this.onmessage?.({ data: JSON.stringify(data) } as MessageEvent);
  }

  triggerError() {
    this.onerror?.();
  }
}

// ── Setup / teardown ──────────────────────────────────────────────────────────

beforeEach(() => {
  vi.stubGlobal('EventSource', MockEventSource);
  addToast.mockClear();
});

afterEach(() => {
  vi.unstubAllGlobals();
});

// ── Helpers ───────────────────────────────────────────────────────────────────

function makePayload(status: string) {
  return {
    reference: 'ref_abc123',
    status,
    updatedAt: new Date().toISOString(),
  };
}

// ── Tests ─────────────────────────────────────────────────────────────────────

describe('usePaystackWebhookStatus', () => {
  it('opens an EventSource pointed at the payment-status stream on mount', () => {
    renderHook(() => usePaystackWebhookStatus());
    expect(fakeEventSource.url).toContain('/api/payment-status/stream');
    expect(fakeEventSource.url).toContain('sessionId=test-session-id');
  });

  describe('status transitions', () => {
    it('shows a success toast on pending → success', () => {
      renderHook(() => usePaystackWebhookStatus());
      fakeEventSource.emit(makePayload('success'));
      expect(addToast).toHaveBeenCalledWith(
        expect.objectContaining({
          severity: 'success',
          message: 'Payment confirmed!',
        }),
      );
    });

    it('shows an error toast on pending → failed', () => {
      renderHook(() => usePaystackWebhookStatus());
      fakeEventSource.emit(makePayload('failed'));
      expect(addToast).toHaveBeenCalledWith(
        expect.objectContaining({ severity: 'error' }),
      );
    });

    it('shows an error toast on pending → reversed', () => {
      renderHook(() => usePaystackWebhookStatus());
      fakeEventSource.emit(makePayload('reversed'));
      expect(addToast).toHaveBeenCalledWith(
        expect.objectContaining({ severity: 'error' }),
      );
    });

    it('shows an error toast on pending → cancelled', () => {
      renderHook(() => usePaystackWebhookStatus());
      fakeEventSource.emit(makePayload('cancelled'));
      expect(addToast).toHaveBeenCalledWith(
        expect.objectContaining({ severity: 'error' }),
      );
    });

    it('does not show a toast for a pending status update', () => {
      renderHook(() => usePaystackWebhookStatus());
      fakeEventSource.emit(makePayload('pending'));
      expect(addToast).not.toHaveBeenCalled();
    });
  });

  describe('stops listening after a terminal state', () => {
    it('closes the EventSource after a success event', () => {
      renderHook(() => usePaystackWebhookStatus());
      fakeEventSource.emit(makePayload('success'));
      expect(fakeEventSource.close).toHaveBeenCalledTimes(1);
    });

    it('closes the EventSource after a failed event', () => {
      renderHook(() => usePaystackWebhookStatus());
      fakeEventSource.emit(makePayload('failed'));
      expect(fakeEventSource.close).toHaveBeenCalledTimes(1);
    });

    it('does not close the EventSource after a pending event', () => {
      renderHook(() => usePaystackWebhookStatus());
      fakeEventSource.emit(makePayload('pending'));
      expect(fakeEventSource.close).not.toHaveBeenCalled();
    });
  });

  describe('handles a closed/errored event source', () => {
    it('calls eventSource.close() when an error fires', () => {
      renderHook(() => usePaystackWebhookStatus());
      fakeEventSource.triggerError();
      expect(fakeEventSource.close).toHaveBeenCalledTimes(1);
    });

    it('closes the EventSource on unmount', () => {
      const { unmount } = renderHook(() => usePaystackWebhookStatus());
      unmount();
      expect(fakeEventSource.close).toHaveBeenCalledTimes(1);
    });

    it('does not throw when the event data is malformed JSON', () => {
      renderHook(() => usePaystackWebhookStatus());
      expect(() => {
        fakeEventSource.onmessage?.({ data: 'not-valid-json' } as MessageEvent);
      }).not.toThrow();
    });
  });
});
