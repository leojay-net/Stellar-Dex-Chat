'use client';

import React, { useState, useEffect, useRef, useCallback } from 'react';
import { Search, X, Calendar, Wallet, ChevronRight } from 'lucide-react';
import { useTheme } from '@/contexts/ThemeContext';
import { useTranslation } from '@/contexts/TranslationContext';
import { ChatSession } from '@/types';
import {
  SearchFilters,
  MessageMatch,
  searchChatHistory,
  splitByHighlights,
  debounce,
} from '@/lib/chatSearch';

interface ChatSearchPanelProps {
  sessions: ChatSession[];
  onSelectResult: (sessionId: string, messageId: string) => void;
  onClose: () => void;
}

/** Renders a single message snippet with keyword highlights. */
function HighlightedSnippet({
  match,
  isDarkMode,
}: {
  match: MessageMatch;
  isDarkMode: boolean;
}) {
  const content = match.message.content;
  // Show a short excerpt centred around the first highlight
  const firstHl = match.highlights[0];
  let snippetStart = 0;
  let snippetEnd = Math.min(content.length, 120);
  if (firstHl) {
    snippetStart = Math.max(0, firstHl[0] - 30);
    snippetEnd = Math.min(content.length, firstHl[1] + 90);
  }
  const snippet = content.slice(snippetStart, snippetEnd);
  const prefix = snippetStart > 0 ? '…' : '';
  const suffix = snippetEnd < content.length ? '…' : '';

  // Re-map highlight positions relative to snippet
  const relativeHighlights = match.highlights
    .map(([s, e]): [number, number] => [s - snippetStart, e - snippetStart])
    .filter(([s, e]) => s >= 0 && e <= snippet.length);

  const segments = splitByHighlights(snippet, relativeHighlights);

  return (
    <p
      className={`text-xs mt-1 leading-relaxed ${isDarkMode ? 'text-gray-400' : 'text-gray-500'}`}
    >
      {prefix}
      {segments.map((seg, i) =>
        seg.highlight ? (
          <mark
            key={i}
            className={`rounded px-0.5 ${isDarkMode ? 'bg-yellow-500/30 text-yellow-200' : 'bg-yellow-200 text-yellow-900'}`}
          >
            {seg.text}
          </mark>
        ) : (
          <span key={i}>{seg.text}</span>
        ),
      )}
      {suffix}
    </p>
  );
}

const EMPTY_FILTERS: SearchFilters = {
  keyword: '',
  walletAddress: '',
  dateFrom: '',
  dateTo: '',
};

export default function ChatSearchPanel({
  sessions,
  onSelectResult,
  onClose,
}: ChatSearchPanelProps) {
  const { isDarkMode } = useTheme();
  const { t, locale } = useTranslation();
  const [filters, setFilters] = useState<SearchFilters>(EMPTY_FILTERS);
  const [results, setResults] = useState<MessageMatch[]>([]);
  const [showAdvanced, setShowAdvanced] = useState(false);
  const [activeIndex, setActiveIndex] = useState(-1);
  const inputRef = useRef<HTMLInputElement>(null);

  // #1183: keep the active-result index in range whenever the result set
  // changes (e.g. a new keystroke narrows/reorders matches).
  useEffect(() => {
    setActiveIndex(results.length > 0 ? 0 : -1);
  }, [results]);

  // Reset all search state whenever the panel is closed so stale results
  // are never shown the next time the panel is opened (#947).
  const handleClose = () => {
    setFilters(EMPTY_FILTERS);
    setResults([]);
    setShowAdvanced(false);
    onClose();
  };

  // Debounced search — runs 300 ms after the last filter change
  // eslint-disable-next-line react-hooks/exhaustive-deps
  const runSearch = useCallback(
    debounce((f: unknown) => {
      const { matches } = searchChatHistory(sessions, f as SearchFilters);
      setResults(matches);
    }, 300),
    [sessions],
  );

  useEffect(() => {
    runSearch(filters);
  }, [filters, runSearch]);

  useEffect(() => {
    inputRef.current?.focus();
  }, []);

  // #1183: ArrowDown/ArrowUp move the active result, Enter selects it,
  // Escape still closes the panel.
  const handleKeyDown = (e: React.KeyboardEvent) => {
    if (e.key === 'Escape') {
      onClose();
      return;
    }
    if (results.length === 0) {
      return;
    }
    if (e.key === 'ArrowDown') {
      e.preventDefault();
      setActiveIndex((i) => (i + 1) % results.length);
    } else if (e.key === 'ArrowUp') {
      e.preventDefault();
      setActiveIndex((i) => (i - 1 + results.length) % results.length);
    } else if (e.key === 'Enter' && activeIndex >= 0) {
      e.preventDefault();
      const match = results[activeIndex];
      if (match) onSelectResult(match.sessionId, match.message.id);
    }
  };

  const hasAnyFilter =
    filters.keyword ||
    filters.walletAddress ||
    filters.dateFrom ||
    filters.dateTo;

  return (
    <div
      className={`flex flex-col h-full ${isDarkMode ? 'bg-gray-900 text-gray-100' : 'bg-white text-gray-900'}`}
      onKeyDown={handleKeyDown}
    >
      {/* Header */}
      <div
        className={`flex items-center gap-2 px-4 py-3 border-b ${isDarkMode ? 'border-gray-700' : 'border-gray-200'}`}
      >
        <Search
          className={`w-4 h-4 flex-shrink-0 ${isDarkMode ? 'text-gray-400' : 'text-gray-500'}`}
        />
        <input
          ref={inputRef}
          type="text"
          placeholder={t('chatSearch.placeholder')}
          value={filters.keyword}
          onChange={(e) =>
            setFilters((f) => ({ ...f, keyword: e.target.value }))
          }
          className={`flex-1 bg-transparent text-sm outline-none placeholder:${isDarkMode ? 'text-gray-500' : 'text-gray-400'}`}
          aria-label={t('chatSearch.keywordAria')}
        />
        {hasAnyFilter && (
          <button
            onClick={() => setFilters(EMPTY_FILTERS)}
            className={`p-1 rounded transition-colors ${isDarkMode ? 'hover:bg-gray-700 text-gray-400' : 'hover:bg-gray-100 text-gray-500'}`}
            title={t('chatSearch.clearFilters')}
          >
            <X className="w-4 h-4" />
          </button>
        )}
        <button
          onClick={handleClose}
          className={`p-1 rounded transition-colors ${isDarkMode ? 'hover:bg-gray-700 text-gray-400' : 'hover:bg-gray-100 text-gray-500'}`}
          title={t('chatSearch.close')}
          aria-label={t('chatSearch.close')}
        >
          <X className="w-4 h-4" />
        </button>
      </div>

      {/* Advanced filters toggle */}
      <div
        className={`px-4 py-2 border-b ${isDarkMode ? 'border-gray-800' : 'border-gray-100'}`}
      >
        <button
          onClick={() => setShowAdvanced((v) => !v)}
          className={`flex items-center gap-1 text-xs font-medium transition-colors ${isDarkMode ? 'text-blue-400 hover:text-blue-300' : 'text-blue-600 hover:text-blue-700'}`}
        >
          <ChevronRight
            className={`w-3.5 h-3.5 transition-transform ${showAdvanced ? 'rotate-90' : ''}`}
          />
          {t('chatSearch.advancedFilters')}
        </button>

        {showAdvanced && (
          <div className="mt-3 grid grid-cols-1 gap-3">
            {/* Wallet address */}
            <label className="flex flex-col gap-1">
              <span
                className={`text-xs font-medium ${isDarkMode ? 'text-gray-400' : 'text-gray-500'}`}
              >
                <Wallet className="inline w-3 h-3 mr-1" />
                {t('chatSearch.walletAddress')}
              </span>
              <input
                type="text"
                placeholder={t('chatSearch.walletPlaceholder')}
                value={filters.walletAddress}
                onChange={(e) =>
                  setFilters((f) => ({ ...f, walletAddress: e.target.value }))
                }
                className={`text-xs px-2 py-1.5 rounded border outline-none focus:ring-1 focus:ring-blue-500 ${isDarkMode ? 'bg-gray-800 border-gray-700 text-gray-200' : 'bg-gray-50 border-gray-200 text-gray-800'}`}
                aria-label={t('chatSearch.walletAria')}
              />
            </label>

            {/* Date range */}
            <div className="flex gap-2">
              <label className="flex flex-col gap-1 flex-1">
                <span
                  className={`text-xs font-medium ${isDarkMode ? 'text-gray-400' : 'text-gray-500'}`}
                >
                  <Calendar className="inline w-3 h-3 mr-1" />
                  {t('chatSearch.from')}
                </span>
                <input
                  type="date"
                  value={filters.dateFrom}
                  onChange={(e) =>
                    setFilters((f) => ({ ...f, dateFrom: e.target.value }))
                  }
                  className={`text-xs px-2 py-1.5 rounded border outline-none focus:ring-1 focus:ring-blue-500 ${isDarkMode ? 'bg-gray-800 border-gray-700 text-gray-200' : 'bg-gray-50 border-gray-200 text-gray-800'}`}
                  aria-label={t('chatSearch.dateFromAria')}
                />
              </label>
              <label className="flex flex-col gap-1 flex-1">
                <span
                  className={`text-xs font-medium ${isDarkMode ? 'text-gray-400' : 'text-gray-500'}`}
                >
                  {t('chatSearch.to')}
                </span>
                <input
                  type="date"
                  value={filters.dateTo}
                  onChange={(e) =>
                    setFilters((f) => ({ ...f, dateTo: e.target.value }))
                  }
                  className={`text-xs px-2 py-1.5 rounded border outline-none focus:ring-1 focus:ring-blue-500 ${isDarkMode ? 'bg-gray-800 border-gray-700 text-gray-200' : 'bg-gray-50 border-gray-200 text-gray-800'}`}
                  aria-label={t('chatSearch.dateToAria')}
                />
              </label>
            </div>
          </div>
        )}
      </div>

      {/* Results */}
      <div className="flex-1 overflow-y-auto">
        {!hasAnyFilter ? (
          <div
            className={`flex flex-col items-center justify-center h-full gap-2 ${isDarkMode ? 'text-gray-500' : 'text-gray-400'}`}
          >
            <Search className="w-8 h-8 opacity-40" />
            <p className="text-sm">{t('chatSearch.typeToSearch')}</p>
          </div>
        ) : results.length === 0 ? (
          <div
            className={`flex flex-col items-center justify-center h-full gap-2 ${isDarkMode ? 'text-gray-500' : 'text-gray-400'}`}
          >
            <p className="text-sm">{t('chatSearch.noResults')}</p>
          </div>
        ) : (
          <ul
            className="divide-y"
            role="listbox"
            aria-label={t('chatSearch.resultsAria')}
          >
            {results.map((match, index) => (
              <li
                key={`${match.sessionId}-${match.message.id}`}
                role="option"
                aria-selected={index === activeIndex}
              >
                <button
                  onClick={() =>
                    onSelectResult(match.sessionId, match.message.id)
                  }
                  onMouseEnter={() => setActiveIndex(index)}
                  className={`w-full text-left px-4 py-3 transition-colors ${
                    index === activeIndex
                      ? isDarkMode
                        ? 'bg-gray-800'
                        : 'bg-gray-50'
                      : isDarkMode
                        ? 'hover:bg-gray-800'
                        : 'hover:bg-gray-50'
                  }`}
                >
                  <p
                    className={`text-xs font-semibold truncate ${isDarkMode ? 'text-blue-400' : 'text-blue-600'}`}
                  >
                    {match.sessionTitle}
                  </p>
                  <p
                    className={`text-[11px] mt-0.5 ${isDarkMode ? 'text-gray-500' : 'text-gray-400'}`}
                  >
                    {match.message.role === 'user'
                      ? t('chatSearch.you')
                      : t('chatSearch.assistant')}{' '}
                    ·{' '}
                    {new Date(match.message.timestamp).toLocaleDateString(
                      locale,
                      {
                        month: 'short',
                        day: 'numeric',
                        year: 'numeric',
                      },
                    )}
                  </p>
                  <HighlightedSnippet match={match} isDarkMode={isDarkMode} />
                </button>
              </li>
            ))}
          </ul>
        )}
      </div>

      {/* Footer count */}
      {hasAnyFilter && (
        <div
          className={`px-4 py-2 border-t text-xs ${isDarkMode ? 'border-gray-800 text-gray-500' : 'border-gray-100 text-gray-400'}`}
        >
          {t(
            results.length === 1
              ? 'chatSearch.resultCountOne'
              : 'chatSearch.resultCountOther',
            { count: results.length },
          )}
        </div>
      )}
    </div>
  );
}
