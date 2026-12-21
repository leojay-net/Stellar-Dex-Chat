import { describe, it, expect } from 'vitest';
import { offlineStatusToastSchema } from './offlineStatusSchema';

describe('offlineStatusToastSchema', () => {
  describe('valid payloads', () => {
    it('accepts a minimal valid payload', () => {
      const result = offlineStatusToastSchema.safeParse({
        message: 'Offline',
        severity: 'info',
      });
      expect(result.success).toBe(true);
    });

    it('accepts all severity values', () => {
      for (const severity of ['success', 'error', 'warning', 'info'] as const) {
        const result = offlineStatusToastSchema.safeParse({
          message: 'msg',
          severity,
        });
        expect(
          result.success,
          `severity '${severity}' should be accepted`,
        ).toBe(true);
      }
    });

    it('accepts an optional positive durationMs', () => {
      const result = offlineStatusToastSchema.safeParse({
        message: 'Connection restored',
        severity: 'success',
        durationMs: 3000,
      });
      expect(result.success).toBe(true);
      if (result.success) expect(result.data.durationMs).toBe(3000);
    });

    it('accepts payload without durationMs', () => {
      const result = offlineStatusToastSchema.safeParse({
        message: 'You are offline',
        severity: 'warning',
      });
      expect(result.success).toBe(true);
      if (result.success) expect(result.data.durationMs).toBeUndefined();
    });
  });

  describe('unknown status values rejected', () => {
    it('rejects an unknown severity string', () => {
      const result = offlineStatusToastSchema.safeParse({
        message: 'msg',
        severity: 'critical',
      });
      expect(result.success).toBe(false);
    });

    it('rejects a numeric severity', () => {
      const result = offlineStatusToastSchema.safeParse({
        message: 'msg',
        severity: 1,
      });
      expect(result.success).toBe(false);
    });

    it('rejects missing severity', () => {
      const result = offlineStatusToastSchema.safeParse({ message: 'msg' });
      expect(result.success).toBe(false);
    });
  });

  describe('negative and zero counters rejected', () => {
    it('rejects durationMs of zero', () => {
      const result = offlineStatusToastSchema.safeParse({
        message: 'msg',
        severity: 'info',
        durationMs: 0,
      });
      expect(result.success).toBe(false);
    });

    it('rejects negative durationMs', () => {
      const result = offlineStatusToastSchema.safeParse({
        message: 'msg',
        severity: 'error',
        durationMs: -1,
      });
      expect(result.success).toBe(false);
    });

    it('rejects empty message string', () => {
      const result = offlineStatusToastSchema.safeParse({
        message: '',
        severity: 'info',
      });
      expect(result.success).toBe(false);
    });
  });
});
