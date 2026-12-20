import React from 'react';
import { fireEvent, render, screen } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import '@testing-library/jest-dom';
import * as Sentry from '@sentry/nextjs';
import GlobalError from '../global-error';

vi.mock('@sentry/nextjs', () => ({
  captureException: vi.fn(),
}));

describe('GlobalError', () => {
  let consoleErrorSpy: ReturnType<typeof vi.spyOn>;

  beforeEach(() => {
    vi.clearAllMocks();
    const originalError = console.error;
    // GlobalError renders <html>/<body>; suppress jsdom's nesting warning inside RTL's <div> container.
    consoleErrorSpy = vi
      .spyOn(console, 'error')
      .mockImplementation((...args: unknown[]) => {
        if (
          typeof args[0] === 'string' &&
          args[0].includes('cannot be a child of') &&
          (args[1] === 'html' || args[0].includes('<html>'))
        ) {
          return;
        }
        originalError(...args);
      });
  });

  afterEach(() => {
    consoleErrorSpy.mockRestore();
  });

  it('captures the error with Sentry on mount', () => {
    const error = new Error('Root layout failed');
    const reset = vi.fn();

    render(<GlobalError error={error} reset={reset} />);

    expect(Sentry.captureException).toHaveBeenCalledTimes(1);
    expect(Sentry.captureException).toHaveBeenCalledWith(error);
    expect(screen.getByRole('alert')).toBeInTheDocument();
    expect(screen.getByText('Something went wrong.')).toBeInTheDocument();
  });

  it('calls reset when the Try again button is clicked', () => {
    const error = new Error('Boom');
    const reset = vi.fn();

    render(<GlobalError error={error} reset={reset} />);

    fireEvent.click(screen.getByRole('button', { name: /try again/i }));

    expect(reset).toHaveBeenCalledTimes(1);
  });

  it('re-reports to Sentry when a new error instance is passed', () => {
    const firstError = new Error('First failure');
    const secondError = new Error('Second failure');
    const reset = vi.fn();

    const { rerender } = render(
      <GlobalError error={firstError} reset={reset} />,
    );
    rerender(<GlobalError error={secondError} reset={reset} />);

    expect(Sentry.captureException).toHaveBeenCalledTimes(2);
    expect(Sentry.captureException).toHaveBeenNthCalledWith(1, firstError);
    expect(Sentry.captureException).toHaveBeenNthCalledWith(2, secondError);
  });
});
