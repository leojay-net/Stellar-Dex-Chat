import { beforeEach, describe, expect, it, vi } from 'vitest';

describe('serverEnv', () => {
  beforeEach(() => {
    vi.resetModules();
    delete process.env.PAYSTACK_SECRET_KEY;
    delete process.env.PAYOUT_PROVIDER;
    delete process.env.ADMIN_IP_ALLOWLIST;
    delete process.env.ADMIN_IP_ALLOWLIST_BYPASS_LOCAL;
    delete process.env.ADMIN_SECRET;
    delete process.env.GEMINI_API_KEY;
  });

  it('parses valid server configuration and applies defaults', async () => {
    process.env.PAYSTACK_SECRET_KEY = 'test-paystack-secret';
    process.env.PAYOUT_PROVIDER = 'test-provider';
    process.env.ADMIN_SECRET = 'test-admin-secret';

    const { serverEnv } = await import('./serverEnv');

    expect(serverEnv.PAYSTACK_SECRET_KEY).toBe('test-paystack-secret');
    expect(serverEnv.PAYOUT_PROVIDER).toBe('test-provider');
    expect(serverEnv.ADMIN_SECRET).toBe('test-admin-secret');
    expect(serverEnv.ADMIN_IP_ALLOWLIST_BYPASS_LOCAL).toBe(false);
  });

  it('allows optional secrets to be absent', async () => {
    const { serverEnv } = await import('./serverEnv');

    expect(serverEnv.PAYOUT_PROVIDER).toBe('paystack');
    expect(serverEnv.PAYSTACK_SECRET_KEY).toBeUndefined();
    expect(serverEnv.ADMIN_SECRET).toBeUndefined();
    expect(serverEnv.GEMINI_API_KEY).toBeUndefined();
  });

  it('reports the offending secret when a value has an invalid type', async () => {
    const { serverSchema } = await import('./serverEnv');
    const result = serverSchema.safeParse({ PAYSTACK_SECRET_KEY: 123 });

    expect(result.success).toBe(false);
    if (!result.success) {
      expect(result.error.format().PAYSTACK_SECRET_KEY?._errors[0]).toContain(
        'expected string',
      );
    }
  });

  it('rejects imports when the server-only guard blocks the module', async () => {
    vi.doUnmock('server-only');

    await expect(import('./serverEnv')).rejects.toThrow(
      'This module cannot be imported from a Client Component module',
    );
  });
});
