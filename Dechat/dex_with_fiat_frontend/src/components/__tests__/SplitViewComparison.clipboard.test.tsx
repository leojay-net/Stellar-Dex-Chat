import React from 'react';
import {
  act,
  render,
  screen,
  fireEvent,
  waitFor,
} from '@testing-library/react';
import { afterEach, describe, it, expect, vi, beforeEach } from 'vitest';
import SplitViewComparison from '../SplitViewComparison';
import { ChatSession } from '@/types';
import { ThemeProvider } from '@/contexts/ThemeContext';
import { TranslationProvider } from '@/contexts/TranslationContext';

// Mock hooks
vi.mock('@/hooks/useOnlineStatus', () => ({
  useOnlineStatus: () => ({
    isOnline: true,
    wasOffline: false,
    resetWasOffline: vi.fn(),
  }),
}));

vi.mock('@/hooks/useToast', () => ({
  useToast: () => ({
    addToast: vi.fn(),
  }),
}));

// Mock clipboard API
Object.assign(navigator, {
  clipboard: {
    writeText: vi.fn(() => Promise.resolve()),
  },
});

function renderWithTheme(ui: React.ReactElement) {
  return render(
    <TranslationProvider>
      <ThemeProvider>{ui}</ThemeProvider>
    </TranslationProvider>,
  );
}

describe('SplitViewComparison - Clipboard Copy', () => {
  const mockSessions: ChatSession[] = [
    {
      id: 'session-1',
      title: 'Test Session 1',
      messages: [
        {
          id: 'msg-1',
          role: 'user',
          content: 'Hello, this is a test message',
          timestamp: new Date('2024-01-01'),
        },
        {
          id: 'msg-2',
          role: 'assistant',
          content: 'This is a response message',
          timestamp: new Date('2024-01-01'),
        },
      ],
      createdAt: new Date('2024-01-01'),
      lastUpdated: new Date('2024-01-01'),
    },
  ];

  const mockSplitView = {
    state: {
      isOpen: true,
      leftSessionId: 'session-1',
      rightSessionId: null,
      selectedMessageId: null,
    },
    open: vi.fn(),
    close: vi.fn(),
    setLeftSession: vi.fn(),
    setRightSession: vi.fn(),
    swapSessions: vi.fn(),
    selectMessage: vi.fn(),
    leftSession: mockSessions[0],
    rightSession: null,
  };

  beforeEach(() => {
    vi.clearAllMocks();
  });

  afterEach(() => {
    vi.useRealTimers();
  });

  it('renders copy button on message hover', () => {
    renderWithTheme(
      <SplitViewComparison splitView={mockSplitView} sessions={mockSessions} />,
    );

    const copyButtons = screen.getAllByTestId('copy-message-btn');
    expect(copyButtons.length).toBeGreaterThan(0);
  });

  it('copies message content to clipboard when copy button is clicked', async () => {
    renderWithTheme(
      <SplitViewComparison splitView={mockSplitView} sessions={mockSessions} />,
    );

    const copyButtons = screen.getAllByTestId('copy-message-btn');
    const firstCopyButton = copyButtons[0];

    fireEvent.click(firstCopyButton);

    await waitFor(() => {
      expect(navigator.clipboard.writeText).toHaveBeenCalledWith(
        'Hello, this is a test message',
      );
    });
  });

  it('shows check icon after successful copy', async () => {
    renderWithTheme(
      <SplitViewComparison splitView={mockSplitView} sessions={mockSessions} />,
    );

    const copyButtons = screen.getAllByTestId('copy-message-btn');
    const firstCopyButton = copyButtons[0];

    fireEvent.click(firstCopyButton);

    await waitFor(() => {
      const checkIcon = firstCopyButton.querySelector('svg.lucide-check');
      expect(checkIcon).toBeInTheDocument();
    });
  });

  it('keeps feedback on the most recently copied message until its own timeout', async () => {
    vi.useFakeTimers();
    renderWithTheme(
      <SplitViewComparison splitView={mockSplitView} sessions={mockSessions} />,
    );

    const [firstCopyButton, secondCopyButton] =
      screen.getAllByTestId('copy-message-btn');
    await act(async () => {
      fireEvent.click(firstCopyButton);
    });
    await act(async () => {
      vi.advanceTimersByTime(1000);
      fireEvent.click(secondCopyButton);
    });
    await act(async () => {
      vi.advanceTimersByTime(1000);
    });

    expect(
      firstCopyButton.querySelector('svg.lucide-copy'),
    ).toBeInTheDocument();
    expect(
      secondCopyButton.querySelector('svg.lucide-check'),
    ).toBeInTheDocument();

    await act(async () => {
      vi.advanceTimersByTime(1000);
    });

    expect(
      secondCopyButton.querySelector('svg.lucide-copy'),
    ).toBeInTheDocument();
  });

  it('does not trigger message selection when copy button is clicked', async () => {
    renderWithTheme(
      <SplitViewComparison splitView={mockSplitView} sessions={mockSessions} />,
    );

    const copyButtons = screen.getAllByTestId('copy-message-btn');
    const firstCopyButton = copyButtons[0];

    fireEvent.click(firstCopyButton);

    expect(mockSplitView.selectMessage).not.toHaveBeenCalled();
  });

  it('handles clipboard API failure gracefully', async () => {
    const writeTextMock = vi.fn(() =>
      Promise.reject(new Error('Clipboard error')),
    );
    Object.assign(navigator, {
      clipboard: {
        writeText: writeTextMock,
      },
    });

    renderWithTheme(
      <SplitViewComparison splitView={mockSplitView} sessions={mockSessions} />,
    );

    const copyButtons = screen.getAllByTestId('copy-message-btn');
    const firstCopyButton = copyButtons[0];

    fireEvent.click(firstCopyButton);

    await waitFor(() => {
      expect(writeTextMock).toHaveBeenCalled();
    });
  });

  it('copy button is accessible with proper aria labels', () => {
    renderWithTheme(
      <SplitViewComparison splitView={mockSplitView} sessions={mockSessions} />,
    );

    const copyButtons = screen.getAllByTestId('copy-message-btn');
    const firstCopyButton = copyButtons[0];

    expect(firstCopyButton).toHaveAttribute(
      'aria-label',
      'Copy message to clipboard',
    );
    expect(firstCopyButton).toHaveAttribute('title', 'Copy message');
  });
});
