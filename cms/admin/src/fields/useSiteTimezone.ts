import { useEffect, useState } from 'react';
import {
  getCachedSiteContext,
  getSiteContextSnapshot,
  subscribeSiteContext,
} from '../api/dashboard.ts';
import { useShellAuthenticated } from '../shell/AdminShellContext.tsx';

export function useSiteTimezone(explicit?: string | null): string {
  const authenticated = useShellAuthenticated();
  const canFetch = authenticated !== false;
  const trimmedExplicit = explicit?.trim();
  const [resolved, setResolved] = useState<string>(
    trimmedExplicit || (canFetch ? getSiteContextSnapshot()?.timezone?.trim() : '') || 'UTC',
  );

  useEffect(() => {
    if (trimmedExplicit) {
      setResolved(trimmedExplicit);
      return;
    }
    if (!canFetch) {
      setResolved('UTC');
      return;
    }
    let active = true;
    const syncTimezone = (tz?: string | null) => {
      if (active) setResolved(tz?.trim() || 'UTC');
    };
    const unsubscribe = subscribeSiteContext((snap) => {
      syncTimezone(snap?.timezone);
    });
    const existing = getSiteContextSnapshot();
    if (existing) {
      syncTimezone(existing.timezone);
    } else {
      void getCachedSiteContext()
        .then((ctx) => syncTimezone(ctx.timezone))
        .catch(() => syncTimezone('UTC'));
    }
    return () => {
      active = false;
      unsubscribe();
    };
  }, [trimmedExplicit, canFetch]);

  return trimmedExplicit || resolved || 'UTC';
}
