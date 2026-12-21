'use client';

import { useState, useEffect, useLayoutEffect } from 'react';

declare global {
  interface Window {
    gtag?: (
      command: 'event',
      action: string,
      params?: Record<string, unknown>,
    ) => void;
  }
}
import {
  FeatureFlag,
  getFeatureFlag,
  FeatureFlagNameSchema,
} from '@/lib/featureFlags';

function trackFeatureFlag(flag: string, enabled: boolean) {
  if (typeof window === 'undefined') return;
  try {
    const key = `ff_telemetry_${flag}`;
    const prev = sessionStorage.getItem(key);
    const next = String(enabled);
    if (prev === next) return;
    sessionStorage.setItem(key, next);
    if (typeof window.gtag === 'function') {
      window.gtag('event', 'feature_flag_evaluated', {
        flag_name: flag,
        flag_enabled: enabled,
      });
    }
  } catch {
    // telemetry must never throw
  }
}

/**
 * Scrolls the element with the given id into view. Uses instant scrolling when
 * the user prefers reduced motion. No-ops on the server or if the element is
 * missing.
 */
function scrollToTarget(targetId: string) {
  if (typeof window === 'undefined') return;
  const element = document.getElementById(targetId);
  if (!element) return;
  const prefersReducedMotion =
    typeof window.matchMedia === 'function' &&
    window.matchMedia('(prefers-reduced-motion: reduce)')?.matches === true;
  element.scrollIntoView({
    behavior: prefersReducedMotion ? 'auto' : 'smooth',
    block: 'center',
  });
}

const useIsomorphicLayoutEffect =
  typeof window !== 'undefined' ? useLayoutEffect : useEffect;

/**
 * Hook to check if a feature flag is enabled.
 * Includes runtime validation using Zod to ensure the flag name is valid.
 * When enabled, automatically scrolls to the specified target element for better UX.
 *
 * @param flag - The name of the feature flag to check.
 * @param scrollTargetId - Optional element ID to scroll to when the flag becomes enabled.
 * @returns boolean indicating if the flag is enabled.
 */
export function useFeatureFlag(flag: FeatureFlag, scrollTargetId?: string) {
  // Initialize to false for safe hydration, then update to actual value.
  const [isEnabled, setIsEnabled] = useState(false);

  useIsomorphicLayoutEffect(() => {
    const validation = FeatureFlagNameSchema.safeParse(flag);

    if (!validation.success) {
      console.error(
        `[useFeatureFlag] Invalid feature flag name: "${flag}". ` +
          `Expected one of: ${Object.keys(FeatureFlagNameSchema.enum).join(', ')}`,
      );
      setIsEnabled(false);
      return;
    }

    function evaluate() {
      const newEnabled = getFeatureFlag(flag);
      setIsEnabled(newEnabled);
      trackFeatureFlag(flag, newEnabled);

      // Auto-scroll when the flag is enabled and a target was provided.
      if (newEnabled && scrollTargetId) {
        scrollToTarget(scrollTargetId);
      }
    }

    evaluate();

    // Re-evaluate when another tab or a dev-tools script modifies localStorage so
    // that flag overrides applied at runtime are picked up without a page reload.
    // The listener MUST be removed on cleanup — failing to do so leaks it on every
    // re-render that changes `flag` or `scrollTargetId` (#1220).
    if (typeof window !== 'undefined') {
      window.addEventListener('storage', evaluate);
      return () => window.removeEventListener('storage', evaluate);
    }
  }, [flag, scrollTargetId]);

  return isEnabled;
}

/**
 * Tailwind classes for `border-t` dividers in settings panels that include
 * feature-flag-gated blocks (e.g. conversion reminders). Using the same
 * tokens as the main header divider avoids a too-faint light-mode border
 * (`border-gray-100`) that looked inconsistent next to `border-gray-200`.
 */
export function featureFlagSectionDividerBorderClass(
  isDarkMode: boolean,
): string {
  return isDarkMode ? 'border-gray-700' : 'border-gray-200';
}

/**
 * Hook to copy text to clipboard with user feedback.
 * Provides a simple way to implement clipboard copy buttons with automatic
 * cleanup of the success state after a short delay.
 *
 * @param successDuration - How long (in ms) to show the "copied" state. Defaults to 2000ms.
 * @returns Object containing:
 *   - copyToClipboard: Function to copy text to clipboard
 *   - isCopied: Boolean indicating if text was recently copied
 *
 * @example
 * ```tsx
 * const { copyToClipboard, isCopied } = useClipboardCopy();
 *
 * <button onClick={() => copyToClipboard('text to copy')}>
 *   {isCopied ? 'Copied!' : 'Copy'}
 * </button>
 * ```
 */
export function useClipboardCopy(successDuration: number = 2000) {
  const [isCopied, setIsCopied] = useState(false);

  const copyToClipboard = async (text: string) => {
    if (typeof window === 'undefined') return;

    try {
      await navigator.clipboard.writeText(text);
      setIsCopied(true);

      // Reset the "copied" state after the specified duration
      setTimeout(() => {
        setIsCopied(false);
      }, successDuration);
    } catch (error) {
      console.error('Failed to copy to clipboard:', error);
      // Optionally, you could show an error state here
    }
  };

  return { copyToClipboard, isCopied };
}
