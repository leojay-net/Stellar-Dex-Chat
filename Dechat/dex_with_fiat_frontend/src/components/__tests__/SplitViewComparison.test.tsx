import React from 'react';
import { describe, expect, it, vi, beforeEach, afterEach } from 'vitest';
import {
  render,
  screen,
  fireEvent,
  cleanup,
  waitFor,
} from '@testing-library/react';
import { renderToString } from 'react-dom/server';
import { ChatSession, ChatMessage } from '@/types';
import { UseSplitViewReturn, SplitViewState } from '@/hooks/useSplitView';
import SplitViewComparison from '@/components/SplitViewComparison';
import { ThemeProvider } from '@/contexts/ThemeContext';
import { TranslationProvider } from '@/contexts/TranslationContext';

// ---------------------------------------------------------------------------
// Mocks
// ---------------------------------------------------------------------------

const { splitViewAddToastMock } = vi.hoisted(() => ({
  splitViewAddToastMock: vi.fn(),
}));

vi.mock('@/hooks/useToast', () => ({
  useToast: () => ({
    toasts: [],
    addToast: splitViewAddToastMock,
    dismissToast: vi.fn(),
    clearToasts: vi.fn(),
  }),
}));

vi.mock('@/contexts/ThemeContext', () => ({
  useTheme: () => ({ isDarkMode: false, toggleDarkMode: vi.fn() }),
  ThemeProvider: ({ children }: { children: React.ReactNode }) => (
    <>{children}</>
  ),
}));

// ---------------------------------------------------------------------------
// Fixtures
// ---------------------------------------------------------------------------

function makeMessage(
  id: string,
  content: string,
  role: 'user' | 'assistant' = 'user',
): ChatMessage {
  return { id, role, content, timestamp: new Date('2024-06-15T10:00:00Z') };
}

function makeSession(
  id: string,
  title: string,
  messages: ChatMessage[] = [],
): ChatSession {
  const now = new Date();
  return { id, title, messages, createdAt: now, lastUpdated: now };
}

const sessionA = makeSession('s1', 'Thread Alpha', [
  makeMessage('m1', 'Hello from thread A'),
  makeMessage('m2', 'Assistant reply A', 'assistant'),
]);

const sessionB = makeSession('s2', 'Thread Beta', [
  makeMessage('m3', 'Hello from thread B'),
]);

const allSessions = [sessionA, sessionB];

function makeSplitView(
  overrides: Partial<SplitViewState> = {},
): UseSplitViewReturn {
  const state: SplitViewState = {
    isOpen: true,
    leftSessionId: 's1',
    rightSessionId: 's2',
    selectedMessageId: null,
    ...overrides,
  };

  return {
    state,
    open: vi.fn(),
    close: vi.fn(),
    setLeftSession: vi.fn(),
    setRightSession: vi.fn(),
    swapSessions: vi.fn(),
    selectMessage: vi.fn(),
    leftSession: allSessions.find((s) => s.id === state.leftSessionId) ?? null,
    rightSession:
      allSessions.find((s) => s.id === state.rightSessionId) ?? null,
  };
}

// ---------------------------------------------------------------------------
// Layout tests
// ---------------------------------------------------------------------------

function renderWithTheme(ui: React.ReactNode) {
  return render(
    <TranslationProvider>
      <ThemeProvider>{ui}</ThemeProvider>
    </TranslationProvider>,
  );
}

describe('SplitViewComparison – layout', () => {
  afterEach(cleanup);
  it('renders nothing when isOpen=false', () => {
    const splitView = makeSplitView({ isOpen: false });
    const { container } = renderWithTheme(
      <SplitViewComparison splitView={splitView} sessions={allSessions} />,
    );
    expect(container.firstChild).toBeNull();
  });

  it('renders both panes when open', () => {
    const splitView = makeSplitView();
    renderWithTheme(
      <SplitViewComparison splitView={splitView} sessions={allSessions} />,
    );
    expect(screen.getByTestId('split-pane-left')).toBeDefined();
    expect(screen.getByTestId('split-pane-right')).toBeDefined();
  });

  it('renders the dialog with correct role and aria-modal', () => {
    const splitView = makeSplitView();
    renderWithTheme(
      <SplitViewComparison splitView={splitView} sessions={allSessions} />,
    );
    const dialog = screen.getByTestId('split-view-comparison');
    expect(dialog.getAttribute('role')).toBe('dialog');
    expect(dialog.getAttribute('aria-modal')).toBe('true');
    expect(dialog.getAttribute('aria-labelledby')).toBe(
      'split-view-comparison-title',
    );
  });

  it('exposes labeled regions and a toolbar for assistive tech', () => {
    const splitView = makeSplitView();
    renderWithTheme(
      <SplitViewComparison splitView={splitView} sessions={allSessions} />,
    );
    expect(
      screen.getByRole('region', { name: /left thread comparison pane/i }),
    ).toBeDefined();
    expect(
      screen.getByRole('region', { name: /right thread comparison pane/i }),
    ).toBeDefined();
    expect(
      screen.getByRole('toolbar', { name: /comparison actions/i }),
    ).toBeDefined();
  });

  it('uses theme CSS variables for surfaces and borders', () => {
    const splitView = makeSplitView();
    const { container } = renderWithTheme(
      <SplitViewComparison splitView={splitView} sessions={allSessions} />,
    );
    const root = container.querySelector(
      '[data-testid="split-view-comparison"]',
    );
    expect(root?.getAttribute('class')).toContain('var(--background)');
    expect(root?.getAttribute('class')).toContain('var(--foreground)');
  });

  it('shows messages from the left session', () => {
    const splitView = makeSplitView();
    renderWithTheme(
      <SplitViewComparison splitView={splitView} sessions={allSessions} />,
    );
    expect(screen.getByText('Hello from thread A')).toBeDefined();
  });

  it('shows messages from the right session', () => {
    const splitView = makeSplitView();
    renderWithTheme(
      <SplitViewComparison splitView={splitView} sessions={allSessions} />,
    );
    expect(screen.getByText('Hello from thread B')).toBeDefined();
  });

  it('shows "Select a thread above" when a pane has no session', () => {
    const splitView = makeSplitView({ rightSessionId: null });
    renderWithTheme(
      <SplitViewComparison splitView={splitView} sessions={allSessions} />,
    );
    expect(screen.getByText('Select a thread above')).toBeDefined();
  });
});

// ---------------------------------------------------------------------------
// Swap / close interaction tests
// ---------------------------------------------------------------------------

describe('SplitViewComparison – interactions', () => {
  let splitView: UseSplitViewReturn;
  afterEach(cleanup);

  beforeEach(() => {
    splitView = makeSplitView();
    renderWithTheme(
      <SplitViewComparison splitView={splitView} sessions={allSessions} />,
    );
  });

  it('calls swapSessions when the Swap button is clicked', () => {
    fireEvent.click(screen.getByTestId('swap-threads-btn'));
    expect(splitView.swapSessions).toHaveBeenCalledOnce();
  });

  it('calls close when the Close button is clicked', () => {
    fireEvent.click(screen.getByTestId('close-split-view-btn'));
    expect(splitView.close).toHaveBeenCalledOnce();
  });
});

// ---------------------------------------------------------------------------
// State sync (synchronized message selection) tests
// ---------------------------------------------------------------------------

describe('SplitViewComparison – message selection sync', () => {
  afterEach(cleanup);
  it('calls selectMessage when a message button is clicked', () => {
    const splitView = makeSplitView();
    renderWithTheme(
      <SplitViewComparison splitView={splitView} sessions={allSessions} />,
    );

    const messageBtn = screen.getAllByRole('button', {
      name: /User message|Assistant message/,
    })[0];
    fireEvent.click(messageBtn);
    expect(splitView.selectMessage).toHaveBeenCalled();
  });

  it('marks the selected message as aria-pressed=true', () => {
    const splitView = makeSplitView({ selectedMessageId: 'm1' });
    renderWithTheme(
      <SplitViewComparison splitView={splitView} sessions={allSessions} />,
    );

    const pressedBtns = screen
      .getAllByRole('button', { name: /User message|Assistant message/ })
      .filter((b) => b.getAttribute('aria-pressed') === 'true');
    expect(pressedBtns.length).toBeGreaterThan(0);
  });

  it('clicking the selected message again calls selectMessage(null) to deselect', () => {
    const selectedId = 'm1';
    const splitView = makeSplitView({ selectedMessageId: selectedId });
    renderWithTheme(
      <SplitViewComparison splitView={splitView} sessions={allSessions} />,
    );

    // Find the already-selected (aria-pressed=true) message button and click it
    const allMsgBtns = screen.getAllByRole('button', {
      name: /User message|Assistant message/,
    });
    const pressedBtn = allMsgBtns.find(
      (b) => b.getAttribute('aria-pressed') === 'true',
    );
    expect(pressedBtn).toBeDefined();
    fireEvent.click(pressedBtn!);
    expect(splitView.selectMessage).toHaveBeenCalledWith(null);
  });
});

// ---------------------------------------------------------------------------
// Network status toasts (Issue #550)
// ---------------------------------------------------------------------------

describe('SplitViewComparison – network status toasts', () => {
  afterEach(() => {
    cleanup();
    splitViewAddToastMock.mockClear();
  });

  it('shows a warning toast when the browser goes offline while open', async () => {
    const splitView = makeSplitView();
    renderWithTheme(
      <SplitViewComparison splitView={splitView} sessions={allSessions} />,
    );

    fireEvent(window, new Event('offline'));

    await waitFor(() => {
      expect(splitViewAddToastMock).toHaveBeenCalledWith(
        expect.objectContaining({
          severity: 'warning',
          message: expect.stringMatching(/offline/i),
        }),
      );
    });
  });

  it('shows a success toast when coming back online after offline', async () => {
    const splitView = makeSplitView();
    renderWithTheme(
      <SplitViewComparison splitView={splitView} sessions={allSessions} />,
    );

    fireEvent(window, new Event('offline'));
    await waitFor(() => expect(splitViewAddToastMock).toHaveBeenCalled());

    splitViewAddToastMock.mockClear();
    fireEvent(window, new Event('online'));

    await waitFor(() => {
      expect(splitViewAddToastMock).toHaveBeenCalledWith(
        expect.objectContaining({
          severity: 'success',
          message: expect.stringMatching(/online|reconnect/i),
        }),
      );
    });
  });

  it('prevents hydration mismatch by not rendering timestamps until mounted', () => {
    const splitView = makeSplitView({ leftSessionId: 's1' });
    const markup = renderToString(
      <TranslationProvider>
        <ThemeProvider>
          <SplitViewComparison splitView={splitView} sessions={allSessions} />
        </ThemeProvider>
      </TranslationProvider>,
    );

    expect(markup).toContain('data-testid="message-timestamp"');
    expect(markup).not.toMatch(
      /\b(Jan|Feb|Mar|Apr|May|Jun|Jul|Aug|Sep|Oct|Nov|Dec)\b/,
    );
  });
});

// ---------------------------------------------------------------------------
// Regression tests for Issue #523 — race condition in online/offline handling
// ---------------------------------------------------------------------------

describe('SplitViewComparison – race condition regression (#523)', () => {
  afterEach(() => {
    cleanup();
    splitViewAddToastMock.mockClear();
  });

  it('detects offline→online transition even when events fire in rapid succession', async () => {
    const splitView = makeSplitView();
    renderWithTheme(
      <SplitViewComparison splitView={splitView} sessions={allSessions} />,
    );

    // Rapid: go offline then immediately back online
    fireEvent(window, new Event('offline'));
    fireEvent(window, new Event('online'));

    await waitFor(() => {
      const calls = splitViewAddToastMock.mock.calls;
      // eslint-disable-next-line @typescript-eslint/no-explicit-any
      const severities = calls.map(
        (c: unknown[]) => (c[0] as { severity: string }).severity,
      );
      // Both the warning and the success toast must have been emitted
      expect(severities).toContain('warning');
      expect(severities).toContain('success');
    });
  });

  it('does not emit a success toast when coming online without a prior offline event', async () => {
    const splitView = makeSplitView();
    renderWithTheme(
      <SplitViewComparison splitView={splitView} sessions={allSessions} />,
    );

    // Fire online without a preceding offline — should not trigger any toast
    fireEvent(window, new Event('online'));

    // Give React time to flush effects
    await new Promise((r) => setTimeout(r, 50));
    expect(splitViewAddToastMock).not.toHaveBeenCalled();
  });

  it('ref is updated after conditional logic so stale reads cannot skip toasts', async () => {
    const splitView = makeSplitView();
    renderWithTheme(
      <SplitViewComparison splitView={splitView} sessions={allSessions} />,
    );

    // First offline/online cycle
    fireEvent(window, new Event('offline'));
    await waitFor(() => expect(splitViewAddToastMock).toHaveBeenCalledTimes(1));

    splitViewAddToastMock.mockClear();
    fireEvent(window, new Event('online'));
    await waitFor(() => expect(splitViewAddToastMock).toHaveBeenCalledTimes(1));

    splitViewAddToastMock.mockClear();

    // Second offline/online cycle — must still work (ref not stale)
    fireEvent(window, new Event('offline'));
    await waitFor(() => expect(splitViewAddToastMock).toHaveBeenCalledTimes(1));
    expect(splitViewAddToastMock.mock.calls[0][0].severity).toBe('warning');
  });
});

// ---------------------------------------------------------------------------
// Dark mode fallback (Issue #838)
// ---------------------------------------------------------------------------

describe('SplitViewComparison – dark mode fallback (#838)', () => {
  afterEach(() => {
    document.documentElement.removeAttribute('data-theme');
  });

  it('exposes data-effective-theme from document data-theme when set to dark', () => {
    document.documentElement.setAttribute('data-theme', 'dark');
    const splitView = makeSplitView();
    renderWithTheme(
      <SplitViewComparison splitView={splitView} sessions={allSessions} />,
    );
    const dialog = screen.getByTestId('split-view-comparison');
    expect(dialog.getAttribute('data-effective-theme')).toBe('dark');
    expect(dialog.className).toContain('bg-slate-950');
  });

  it('exposes data-effective-theme light and light fallback classes', () => {
    document.documentElement.setAttribute('data-theme', 'light');
    const splitView = makeSplitView();
    renderWithTheme(
      <SplitViewComparison splitView={splitView} sessions={allSessions} />,
    );
    const dialog = screen.getByTestId('split-view-comparison');
    expect(dialog.getAttribute('data-effective-theme')).toBe('light');
    expect(dialog.className).toContain('bg-slate-50');
  });

  it('keeps CSS variable classes alongside fallback surface colours', () => {
    document.documentElement.setAttribute('data-theme', 'dark');
    const splitView = makeSplitView();
    renderWithTheme(
      <SplitViewComparison splitView={splitView} sessions={allSessions} />,
    );
    const dialog = screen.getByTestId('split-view-comparison');
    expect(dialog.className).toContain('var(--background)');
    expect(dialog.className).toContain('bg-slate-950');
  });
});

// ---------------------------------------------------------------------------
// Optimistic UI updates
// ---------------------------------------------------------------------------

describe('SplitViewComparison – optimistic UI updates', () => {
  afterEach(cleanup);

  it('optimistically updates message selection immediately on click', () => {
    const splitView = makeSplitView();
    renderWithTheme(
      <SplitViewComparison splitView={splitView} sessions={allSessions} />,
    );

    const messageBtn = screen.getAllByRole('button', {
      name: /User message|Assistant message/,
    })[0];
    fireEvent.click(messageBtn);

    // Optimistically shows the "Message selected" badge immediately
    expect(screen.getByText('Message selected')).toBeInTheDocument();
    expect(messageBtn).toHaveAttribute('aria-pressed', 'true');
  });

  it('optimistically swaps threads immediately on swap button click', () => {
    const splitView = makeSplitView({
      leftSessionId: 's1',
      rightSessionId: 's2',
    });
    renderWithTheme(
      <SplitViewComparison splitView={splitView} sessions={allSessions} />,
    );

    // Left pane has Thread Alpha, Right pane has Thread Beta
    const leftPane = screen.getByTestId('split-pane-left');
    const rightPane = screen.getByTestId('split-pane-right');
    expect(leftPane).toHaveTextContent('Hello from thread A');
    expect(rightPane).toHaveTextContent('Hello from thread B');

    // Click Swap
    fireEvent.click(screen.getByTestId('swap-threads-btn'));

    // Optimistically swapped immediately
    expect(leftPane).toHaveTextContent('Hello from thread B');
    expect(rightPane).toHaveTextContent('Hello from thread A');
  });

  it('optimistically updates thread selection when changing dropdown', () => {
    const splitView = makeSplitView({
      leftSessionId: 's1',
      rightSessionId: null,
    });
    renderWithTheme(
      <SplitViewComparison splitView={splitView} sessions={allSessions} />,
    );

    const rightSelect = screen.getByRole('combobox', {
      name: /Select Right thread/i,
    });
    fireEvent.change(rightSelect, { target: { value: 's2' } });

    // Right pane immediately shows thread B messages
    const rightPane = screen.getByTestId('split-pane-right');
    expect(rightPane).toHaveTextContent('Hello from thread B');
  });
});
