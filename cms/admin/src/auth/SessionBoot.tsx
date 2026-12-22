import { useEffect, useState } from 'react';
import { getAuthMe } from '../api/auth.ts';
import { ApiClientError } from '../api/client.ts';
import { AdminButton } from '../components/AdminPrimitives.tsx';
import { __ } from '../i18n/index.tsx';
import type { AuthResponse } from '../types.ts';

export function SessionBoot({ onResolve }: { onResolve: (auth: AuthResponse | null) => void }) {
  const [attempt, setAttempt] = useState(0);
  const [phase, setPhase] = useState<'pending' | 'loading' | 'failed'>('pending');

  useEffect(() => {
    const controller = new AbortController();
    const timer = window.setTimeout(() => setPhase('loading'), 200);
    const fail = () => {
      window.clearTimeout(timer);
      setPhase('failed');
    };
    // A failure in post-login data loading must never be treated as a guest session.
    void getAuthMe(controller.signal).then(auth => {
      if (controller.signal.aborted) return;
      if (!auth?.user?.id || !auth.csrf_token) return fail();
      onResolve(auth);
    }, error => {
      if (controller.signal.aborted) return;
      if (error instanceof ApiClientError && error.status === 401) onResolve(null);
      else fail();
    });
    return () => {
      controller.abort();
      window.clearTimeout(timer);
    };
  }, [attempt]);

  return (
    <main className="od-root od-auth-layout flex min-h-screen flex-col items-center justify-center gap-4 px-4 text-center text-sm"
      data-testid="session-boot" aria-busy={phase !== 'failed'}>
      {phase !== 'pending' && <div className="od-logo od-logo-large" aria-hidden="true">O</div>}
      {phase === 'loading' && <p role="status">{__("Checking session status…")}</p>}
      {phase === 'failed' && <>
        <p role="alert">{__("Could not check server status.")}</p>
        <AdminButton type="button" onClick={() => {
          setPhase('pending');
          setAttempt(value => value + 1);
        }}>{__("Retry")}</AdminButton>
      </>}
    </main>
  );
}
