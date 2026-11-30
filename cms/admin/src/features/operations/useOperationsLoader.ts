import { useCallback, useEffect, useRef, useState } from 'react';

/** Only the newest completed request may update a list after a filter change. */
export function useOperationsLoader<T>(onError: (reason: unknown) => void) {
  const [loading, setLoading] = useState(false);
  const serial = useRef(0);
  const errorRef = useRef(onError); errorRef.current = onError;
  useEffect(() => () => { serial.current += 1; }, []);
  const run = useCallback(async (request: () => Promise<T>, apply: (value: T) => void) => {
    const current = ++serial.current;
    setLoading(true);
    try {
      const value = await request();
      if (current === serial.current) apply(value);
    } catch (reason) { if (current === serial.current) errorRef.current(reason); }
    finally { if (current === serial.current) setLoading(false); }
  }, []);
  return [loading, run] as const;
}
