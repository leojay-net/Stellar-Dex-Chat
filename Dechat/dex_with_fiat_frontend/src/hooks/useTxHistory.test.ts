import { describe, it, expect, beforeEach, afterEach, vi } from 'vitest';
import { renderHook, act } from '@testing-library/react';
import type { TransactionHistoryEntry } from '@/types';

// The store is a module-level singleton. We reset its state between tests
// by calling clearEntries() and clearing localStorage.
// Tests that need a fresh constructor (localStorage load / error paths)
// use vi.resetModules() + a dynamic import to get a new singleton.

const TX_HISTORY_KEY = 'stellar_tx_history';

function makeEntry(
  overrides: Partial<Omit<TransactionHistoryEntry, 'id' | 'createdAt'>> = {},
): Omit<TransactionHistoryEntry, 'id' | 'createdAt'> {
  return {
    kind: 'deposit',
    status: 'pending',
    amount: '100',
    asset: 'USDC',
    message: 'Test deposit',
    ...overrides,
  };
}

describe('useTxHistory', () => {
  // Lazily import the hook so early vi.resetModules() calls get a fresh module.
  let useTxHistory: () => ReturnType<
    typeof import('./useTxHistory').useTxHistory
  >;

  beforeEach(async () => {
    localStorage.clear();
    vi.resetModules();
    ({ useTxHistory } = await import('./useTxHistory'));
  });

  afterEach(() => {
    localStorage.clear();
  });

  // ── addEntry ──────────────────────────────────────────────────────────────

  describe('addEntry', () => {
    it('adds a new entry to the beginning of the list', () => {
      const { result } = renderHook(() => useTxHistory());

      act(() => {
        result.current.addEntry(makeEntry({ message: 'First' }));
        result.current.addEntry(makeEntry({ message: 'Second' }));
      });

      expect(result.current.entries).toHaveLength(2);
      expect(result.current.entries[0].message).toBe('Second');
      expect(result.current.entries[1].message).toBe('First');
    });

    it('assigns a unique id and a createdAt Date to the returned entry', () => {
      const { result } = renderHook(() => useTxHistory());

      let entry!: TransactionHistoryEntry;
      act(() => {
        entry = result.current.addEntry(makeEntry());
      });

      expect(typeof entry.id).toBe('string');
      expect(entry.id.length).toBeGreaterThan(0);
      expect(entry.createdAt).toBeInstanceOf(Date);
    });

    it('caps history at 100 entries', () => {
      const { result } = renderHook(() => useTxHistory());

      act(() => {
        for (let i = 0; i < 105; i++) {
          result.current.addEntry(makeEntry({ message: `entry-${i}` }));
        }
      });

      expect(result.current.entries).toHaveLength(100);
    });

    it('persists entries to localStorage after add', () => {
      const { result } = renderHook(() => useTxHistory());

      act(() => {
        result.current.addEntry(makeEntry({ message: 'Persisted' }));
      });

      const stored = localStorage.getItem(TX_HISTORY_KEY);
      expect(stored).not.toBeNull();
      const parsed = JSON.parse(stored!);
      expect(parsed).toHaveLength(1);
      expect(parsed[0].message).toBe('Persisted');
    });
  });

  // ── updateEntry ───────────────────────────────────────────────────────────

  describe('updateEntry', () => {
    it('updates a specific entry by id', () => {
      const { result } = renderHook(() => useTxHistory());

      let id!: string;
      act(() => {
        id = result.current.addEntry(makeEntry({ status: 'pending' })).id;
      });

      act(() => {
        result.current.updateEntry(id, {
          status: 'completed',
          txHash: 'abc123',
        });
      });

      const updated = result.current.entries.find((e) => e.id === id);
      expect(updated?.status).toBe('completed');
      expect(updated?.txHash).toBe('abc123');
    });

    it('leaves other entries unchanged', () => {
      const { result } = renderHook(() => useTxHistory());

      let id1!: string;
      let id2!: string;
      act(() => {
        id1 = result.current.addEntry(makeEntry({ message: 'A' })).id;
        id2 = result.current.addEntry(makeEntry({ message: 'B' })).id;
      });

      act(() => {
        result.current.updateEntry(id1, { status: 'failed' });
      });

      const e2 = result.current.entries.find((e) => e.id === id2);
      expect(e2?.status).toBe('pending');
    });

    it('persists updated entries to localStorage', () => {
      const { result } = renderHook(() => useTxHistory());

      let id!: string;
      act(() => {
        id = result.current.addEntry(makeEntry()).id;
      });
      act(() => {
        result.current.updateEntry(id, { txHash: 'hash-xyz' });
      });

      const stored = JSON.parse(localStorage.getItem(TX_HISTORY_KEY)!);
      expect(stored[0].txHash).toBe('hash-xyz');
    });
  });

  // ── clearEntries ──────────────────────────────────────────────────────────

  describe('clearEntries', () => {
    it('removes all entries', () => {
      const { result } = renderHook(() => useTxHistory());

      act(() => {
        result.current.addEntry(makeEntry());
        result.current.addEntry(makeEntry());
      });
      expect(result.current.entries).toHaveLength(2);

      act(() => {
        result.current.clearEntries();
      });

      expect(result.current.entries).toHaveLength(0);
    });

    it('writes an empty array to localStorage after clear', () => {
      const { result } = renderHook(() => useTxHistory());

      act(() => {
        result.current.addEntry(makeEntry());
        result.current.clearEntries();
      });

      const stored = JSON.parse(localStorage.getItem(TX_HISTORY_KEY)!);
      expect(stored).toEqual([]);
    });
  });

  // ── Load from existing localStorage ───────────────────────────────────────

  describe('loading from localStorage', () => {
    it('restores entries from a valid localStorage value on construction', async () => {
      const now = new Date().toISOString();
      localStorage.setItem(
        TX_HISTORY_KEY,
        JSON.stringify([
          {
            id: 'restored-1',
            kind: 'deposit',
            status: 'completed',
            amount: '50',
            asset: 'XLM',
            message: 'Restored entry',
            createdAt: now,
          },
        ]),
      );

      // Fresh module so the constructor reads the pre-seeded localStorage.
      vi.resetModules();
      const { useTxHistory: freshHook } = await import('./useTxHistory');
      const { result } = renderHook(() => freshHook());

      expect(result.current.entries).toHaveLength(1);
      expect(result.current.entries[0].id).toBe('restored-1');
      expect(result.current.entries[0].createdAt).toBeInstanceOf(Date);
    });

    it('starts with an empty list when localStorage is empty', () => {
      const { result } = renderHook(() => useTxHistory());
      expect(result.current.entries).toHaveLength(0);
    });
  });

  // ── Error handling ────────────────────────────────────────────────────────

  describe('error handling', () => {
    it('falls back to empty entries when localStorage contains invalid JSON', async () => {
      localStorage.setItem(TX_HISTORY_KEY, 'not-valid-json{{{');

      vi.resetModules();
      const { useTxHistory: freshHook } = await import('./useTxHistory');
      const { result } = renderHook(() => freshHook());

      // Should not throw and should return an empty list.
      expect(result.current.entries).toHaveLength(0);
    });

    it('does not throw when localStorage.setItem throws a quota error', () => {
      const { result } = renderHook(() => useTxHistory());

      vi.spyOn(Storage.prototype, 'setItem').mockImplementationOnce(() => {
        throw new DOMException('QuotaExceededError');
      });

      expect(() => {
        act(() => {
          result.current.addEntry(makeEntry({ message: 'quota test' }));
        });
      }).not.toThrow();

      // The in-memory entry should still be recorded even if persist failed.
      expect(result.current.entries[0].message).toBe('quota test');
    });
  });

  // ── exportEntries ─────────────────────────────────────────────────────────

  describe('exportEntries', () => {
    it('returns a JSON string of entries with ISO createdAt strings', () => {
      const { result } = renderHook(() => useTxHistory());

      act(() => {
        result.current.addEntry(makeEntry({ message: 'Export me' }));
      });

      const exported = result.current.exportEntries();
      const parsed = JSON.parse(exported);
      expect(parsed).toHaveLength(1);
      expect(typeof parsed[0].createdAt).toBe('string');
      expect(parsed[0].message).toBe('Export me');
    });

    it('returns a JSON array of zero items when history is empty', () => {
      const { result } = renderHook(() => useTxHistory());
      const exported = result.current.exportEntries();
      expect(JSON.parse(exported)).toEqual([]);
    });
  });
});

// Extra coverage: updateEntry with unknown id is a no-op
describe('updateEntry — unknown id', () => {
  it('leaves the list unchanged when id is not found', async () => {
    vi.resetModules();
    const { useTxHistory: h } = await import('./useTxHistory');
    const { result } = renderHook(() => h());

    act(() => {
      result.current.addEntry(makeEntry({ message: 'keep me' }));
    });
    const snap = result.current.entries[0].status;

    act(() => {
      result.current.updateEntry('ghost-id', { status: 'failed' });
    });

    expect(result.current.entries[0].status).toBe(snap);
  });
});
