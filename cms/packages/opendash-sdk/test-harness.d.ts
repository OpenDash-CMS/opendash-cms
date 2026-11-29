import type { EnvelopeKind, ExecutionPrincipal, OdEnvelope, OpenDashHostApi } from "./index.d.ts";

export interface TestHostOptions {
  kv?: Record<string, unknown>;
  content?: Array<Record<string, unknown>>;
  taxonomy?: Record<string, Array<Record<string, unknown>>>;
  media?: Record<string, Record<string, unknown>>;
  siteOptions?: Record<string, unknown>;
  settings?: Record<string, unknown>;
  secrets?: Record<string, string>;
  httpHandler?: (req: {
    method: string;
    url: string;
    headers: Record<string, string>;
    body?: string;
    timeout_ms?: number;
  }) => { status: number; headers?: Record<string, string>; body?: string };
}

export interface TestHost {
  readonly od: OpenDashHostApi;
  readonly state: {
    kv: Map<string, unknown>;
    logs: Array<{ level: string; message: string }>;
    savedContent: Array<Record<string, unknown>>;
    deletedContent: Array<Record<string, unknown>>;
    httpRequests: Array<Record<string, unknown>>;
  };
  loadModule(registerFn: (od: OpenDashHostApi) => void): void;
  dispatch<TPayload = Record<string, unknown>>(
    envelope: Partial<OdEnvelope<TPayload>> & { kind?: EnvelopeKind; event: string; principal?: ExecutionPrincipal }
  ): Promise<{ ok: boolean; value?: unknown; error_type?: string; error?: string }>;
  runAction<TPayload = Record<string, unknown>>(
    actionId: string,
    payload?: TPayload,
    principal?: ExecutionPrincipal
  ): Promise<{ ok: boolean; value?: unknown; error_type?: string; error?: string }>;
  runRoute(
    routeId: string,
    payload?: Record<string, unknown>,
    principal?: ExecutionPrincipal
  ): Promise<{ ok: boolean; value?: unknown; error_type?: string; error?: string }>;
  runCron<TPayload = Record<string, unknown>>(
    jobId: string,
    payload?: TPayload
  ): Promise<{ ok: boolean; value?: unknown; error_type?: string; error?: string }>;
}

export declare function createTestHost(options?: TestHostOptions): TestHost;
