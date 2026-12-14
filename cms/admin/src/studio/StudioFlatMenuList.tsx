import type { ReactNode } from 'react';

export function StudioGroupSection({
  label,
  className = '',
  children,
}: {
  label?: string;
  className?: string;
  children: ReactNode;
}) {
  return (
    <section className={className}>
      {label ? (
        <div className="px-4 pt-5 pb-1.5 text-[11px] font-semibold uppercase tracking-wider text-zinc-500">
          {label}
        </div>
      ) : null}
      <div className="divide-y divide-zinc-200 border-y border-zinc-200 bg-white">
        {children}
      </div>
    </section>
  );
}

export function StudioFlatMenuRow({
  title,
  subtitle,
  swatches,
  badge,
  dirty = false,
  tooltip,
  disabled = false,
  testId,
  onClick,
}: {
  title: string;
  subtitle?: string | null;
  swatches?: string[];
  badge?: string | null;
  dirty?: boolean;
  tooltip?: string;
  disabled?: boolean;
  testId?: string;
  onClick: () => void;
}) {
  return (
    <button
      type="button"
      data-testid={testId}
      title={tooltip}
      disabled={disabled}
      onClick={onClick}
      className="group flex w-full items-center justify-between gap-3 border-l-[3px] border-l-transparent bg-white px-4 py-3 text-left transition-colors hover:border-l-od-accent hover:bg-zinc-50 focus:outline-none focus-visible:border-l-od-accent focus-visible:bg-zinc-50 disabled:cursor-not-allowed disabled:opacity-50"
    >
      <span className="min-w-0 flex-1">
        <span className="flex items-center gap-2 text-[13px] font-medium text-zinc-800 group-hover:text-zinc-950">
          <span className="truncate">{title}</span>
          {dirty ? (
            <span
              className="inline-block h-2 w-2 shrink-0 rounded-full bg-amber-500"
              aria-hidden="true"
            />
          ) : null}
        </span>
        {subtitle ? (
          <span className="mt-0.5 block truncate text-[11px] text-zinc-500">
            {subtitle}
          </span>
        ) : null}
      </span>

      <span className="flex shrink-0 items-center gap-2">
        {swatches && swatches.length > 0 ? (
          <span className="flex items-center -space-x-1" aria-hidden="true">
            {swatches.slice(0, 4).map((hex, index) => (
              <span
                key={`${hex}-${index}`}
                className="inline-block h-3.5 w-3.5 rounded-full border border-white ring-1 ring-zinc-300"
                style={{ backgroundColor: hex }}
              />
            ))}
          </span>
        ) : null}
        {badge ? (
          <span className="text-[11px] font-medium text-zinc-400">
            {badge}
          </span>
        ) : null}
        <svg
          className="h-4 w-4 text-zinc-400 transition-transform group-hover:translate-x-0.5 group-hover:text-zinc-700"
          fill="none"
          viewBox="0 0 24 24"
          strokeWidth="1.75"
          stroke="currentColor"
          aria-hidden="true"
        >
          <path strokeLinecap="round" strokeLinejoin="round" d="M8.25 4.5l7.5 7.5-7.5 7.5" />
        </svg>
      </span>
    </button>
  );
}
