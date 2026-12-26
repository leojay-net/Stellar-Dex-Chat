import { beforeEach, describe, expect, it, vi } from 'vitest';
import { NextRequest } from 'next/server';

const applyRateLimitMock = vi.fn<(...args: unknown[]) => null>(() => null);
const getTransferStatusMock = vi.fn();
const setTransferStatusMock = vi.fn();

vi.mock('@/lib/rateLimit', () => ({
  applyRateLimit: (
    ...args: Parameters<typeof import('@/lib/rateLimit').applyRateLimit>
  ) => applyRateLimitMock(...args),
  getClientIp: vi.fn(() => '127.0.0.1'),
}));

vi.mock('@/lib/transferStore', () => ({
  getTransferStatus: (...args: unknown[]) => getTransferStatusMock(...args),
  setTransferStatus: (...args: unknown[]) => setTransferStatusMock(...args),
}));

const { GET, POST } = await import('./route');

function makeGetRequest(reference: string) {
  return new NextRequest(
    new Request(`http://localhost/api/transfer-status/${reference}`, {
      method: 'GET',
    }),
  );
}

function makeParams(reference: string) {
  return { params: Promise.resolve({ reference }) };
}

beforeEach(() => {
  vi.clearAllMocks();
  applyRateLimitMock.mockReturnValue(null);
});

describe('GET /api/transfer-status/[reference]', () => {
  describe('known reference returns its status', () => {
    it('returns 200 with the stored transfer record', async () => {
      const record = {
        reference: 'REF-001',
        status: 'success',
        amount: 500,
        updatedAt: '2026-12-21T00:00:00.000Z',
      };
      getTransferStatusMock.mockReturnValue(record);

      const res = await GET(makeGetRequest('REF-001'), makeParams('REF-001'));
      const body = await res.json();

      expect(res.status).toBe(200);
      expect(body.success).toBe(true);
      expect(body.data).toMatchObject(record);
    });

    it('returns pending status when reference is not in the store', async () => {
      getTransferStatusMock.mockReturnValue(null);

      const res = await GET(
        makeGetRequest('UNKNOWN-REF'),
        makeParams('UNKNOWN-REF'),
      );
      const body = await res.json();

      expect(res.status).toBe(200);
      expect(body.success).toBe(true);
      expect(body.data.reference).toBe('UNKNOWN-REF');
      expect(body.data.status).toBe('pending');
    });
  });

  describe('malformed reference returns 400', () => {
    it('returns 400 when reference is an empty string', async () => {
      const res = await GET(makeGetRequest(''), makeParams(''));
      const body = await res.json();

      expect(res.status).toBe(400);
      expect(body.success).toBe(false);
      expect(body.message).toMatch(/required/i);
    });
  });

  describe('rate limit is applied', () => {
    it('returns the rate-limit response from POST when limit is exceeded', async () => {
      const limitResponse = new Response(
        JSON.stringify({ success: false, message: 'Too many requests' }),
        { status: 429 },
      );
      applyRateLimitMock.mockReturnValue(limitResponse as never);

      const postReq = new NextRequest(
        new Request('http://localhost/api/transfer-status/REF-001', {
          method: 'POST',
          body: JSON.stringify({}),
          headers: { 'content-type': 'application/json' },
        }),
      );
      const res = await POST(postReq, makeParams('REF-001'));

      expect(res.status).toBe(429);
      expect(applyRateLimitMock).toHaveBeenCalledWith(
        '127.0.0.1',
        '/api/transfer-status',
        expect.objectContaining({ maxRequests: 5, windowMs: 60_000 }),
      );
    });
  });
});
