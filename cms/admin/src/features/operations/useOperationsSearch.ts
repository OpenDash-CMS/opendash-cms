import { useEffect, useState } from 'react';

export function useOperationsSearch(value: string): string {
  const [query, setQuery] = useState(value);
  useEffect(() => {
    const timer = window.setTimeout(() => setQuery(value.trim()), 300);
    return () => window.clearTimeout(timer);
  }, [value]);
  return query;
}
