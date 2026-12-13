import { metadataLabel } from '../i18n/metadata.ts';
import React from 'react';
export type AdminButtonVariant = 'primary' | 'secondary' | 'ghost' | 'danger';
export type AdminButtonSize = 'sm' | 'md';

export interface AdminButtonProps extends React.ButtonHTMLAttributes<HTMLButtonElement> {
  variant?: AdminButtonVariant;
  size?: AdminButtonSize;
  loading?: boolean;
}

const BUTTON_BASE =
  'inline-flex items-center justify-center gap-1.5 rounded-md font-medium whitespace-nowrap transition-colors ' +
  'focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-od-accent ' +
  'disabled:pointer-events-none disabled:opacity-50';

const BUTTON_VARIANTS: Record<AdminButtonVariant, string> = {
  primary: 'bg-od-accent text-white hover:bg-od-accent-hover shadow-2xs disabled:bg-zinc-200 disabled:text-zinc-600 disabled:opacity-100',
  secondary: 'border border-zinc-300 bg-white text-zinc-800 hover:bg-zinc-50 hover:border-zinc-400',
  ghost: 'bg-transparent text-zinc-700 hover:bg-zinc-100 hover:text-zinc-950',
  danger: 'border border-rose-200 bg-rose-50 text-rose-700 hover:bg-rose-100 hover:border-rose-300 disabled:border-zinc-200 disabled:bg-zinc-100 disabled:text-zinc-400 disabled:opacity-100',
};

const BUTTON_SIZES: Record<AdminButtonSize, string> = {
  sm: 'h-8 px-2.5 text-xs',
  md: 'h-9 px-3.5 text-sm',
};

export const AdminButton = React.forwardRef<HTMLButtonElement, AdminButtonProps>(
  ({ variant = 'secondary', size = 'md', loading = false, type = 'button', disabled, className = '', children, ...props }, ref) => (
    <button
      ref={ref}
      type={type}
      disabled={Boolean(disabled || loading)}
      aria-busy={loading || undefined}
      className={`${BUTTON_BASE} ${BUTTON_VARIANTS[variant]} ${BUTTON_SIZES[size]} ${className}`.trim()}
      {...props}
    >
      {loading && (
        <span
          className="inline-block h-3.5 w-3.5 shrink-0 animate-spin rounded-full border-2 border-current border-r-transparent"
          aria-hidden="true"
        />
      )}
      {children}
    </button>
  ),
);
AdminButton.displayName = 'AdminButton';

export type AdminLinkButtonTone = 'accent' | 'muted' | 'strong' | 'danger' | 'unstyled';

export interface AdminLinkButtonProps extends React.ButtonHTMLAttributes<HTMLButtonElement> {
  tone?: AdminLinkButtonTone;
}

const LINK_BUTTON_TONES: Record<AdminLinkButtonTone, string> = {
  accent: 'inline rounded text-left font-medium text-od-accent hover:text-od-accent-hover hover:underline',
  muted: 'inline rounded text-left font-medium text-zinc-700 hover:text-od-accent hover:underline',
  strong: 'inline rounded text-left font-semibold text-zinc-950 hover:text-od-accent',
  danger: 'inline rounded text-left font-medium text-rose-600 hover:text-rose-700 hover:underline',
  unstyled: '',
};

export const AdminLinkButton = React.forwardRef<HTMLButtonElement, AdminLinkButtonProps>(
  ({ tone = 'accent', type = 'button', className = '', ...props }, ref) => (
    <button
      ref={ref}
      type={type}
      className={`transition-colors focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-od-accent disabled:cursor-not-allowed disabled:opacity-50 ${LINK_BUTTON_TONES[tone]} ${className}`.trim()}
      {...props}
    />
  ),
);
AdminLinkButton.displayName = 'AdminLinkButton';

export type AdminBadgeTone = 'neutral' | 'success' | 'warning' | 'danger';

export interface AdminBadgeProps extends React.HTMLAttributes<HTMLSpanElement> {
  tone?: AdminBadgeTone;
}

const BADGE_TONES: Record<AdminBadgeTone, string> = {
  neutral: 'bg-zinc-100 text-zinc-700 ring-zinc-200',
  success: 'bg-emerald-50 text-emerald-700 ring-emerald-200',
  warning: 'bg-amber-50 text-amber-800 ring-amber-200',
  danger: 'bg-rose-50 text-rose-700 ring-rose-200',
};

export const AdminBadge: React.FC<AdminBadgeProps> = ({
  tone = 'neutral',
  className = '',
  ...props
}) => (
  <span
    className={`inline-flex items-center whitespace-nowrap rounded-full px-2 py-0.5 text-xs font-medium ring-1 ring-inset ${BADGE_TONES[tone]} ${className}`.trim()}
    {...props}
  />
);

export type AdminAlertTone = 'info' | 'success' | 'warning' | 'error';

export interface AdminAlertProps extends React.HTMLAttributes<HTMLDivElement> {
  tone?: AdminAlertTone;
}

const ALERT_TONES: Record<AdminAlertTone, string> = {
  info: 'border-sky-200 bg-sky-50 text-sky-900',
  success: 'border-emerald-200 bg-emerald-50 text-emerald-800',
  warning: 'border-amber-200 bg-amber-50 text-amber-900',
  error: 'border-rose-200 bg-rose-50 text-rose-800',
};

export const AdminAlert: React.FC<AdminAlertProps> = ({
  tone = 'info',
  role,
  className = '',
  ...props
}) => (
  <div
    role={role ?? (tone === 'error' ? 'alert' : 'status')}
    className={`rounded-lg border px-3.5 py-2.5 text-sm ${ALERT_TONES[tone]} ${className}`.trim()}
    {...props}
  />
);

export interface AdminTabItem<T extends string = string> {
  id: T;
  label: string;
  badge?: string | number;
  badgeTone?: AdminBadgeTone;
  dirty?: boolean;
  disabled?: boolean;
}

export interface AdminTabsProps<T extends string = string> {
  tabs: readonly AdminTabItem<T>[];
  activeId: T;
  onChange: (id: T) => void;
  ariaLabel: string;
  testId?: string;
  idPrefix?: string;
  wrap?: boolean;
  className?: string;
}

const TAB_BADGE_TONES: Record<AdminBadgeTone, string> = {
  neutral: 'bg-zinc-100 text-zinc-700',
  success: 'bg-emerald-100 text-emerald-800',
  warning: 'bg-amber-100 text-amber-800',
  danger: 'bg-rose-100 text-rose-800',
};

export function AdminTabs<T extends string = string>({
  tabs,
  activeId,
  onChange,
  ariaLabel,
  testId,
  idPrefix,
  wrap = false,
  className = '',
}: AdminTabsProps<T>) {
  const tabRefs = React.useRef<Array<HTMLButtonElement | null>>([]);

  const handleKeyDown = (event: React.KeyboardEvent<HTMLButtonElement>, currentIndex: number) => {
    const enabledIndices = tabs
      .map((tab, idx) => (tab.disabled ? -1 : idx))
      .filter((idx) => idx >= 0);
    if (enabledIndices.length === 0) return;

    let nextIndex: number | null = null;
    if (event.key === 'ArrowRight') {
      const pos = enabledIndices.indexOf(currentIndex);
      nextIndex = enabledIndices[(pos + 1) % enabledIndices.length];
    } else if (event.key === 'ArrowLeft') {
      const pos = enabledIndices.indexOf(currentIndex);
      nextIndex = enabledIndices[(pos - 1 + enabledIndices.length) % enabledIndices.length];
    } else if (event.key === 'Home') {
      nextIndex = enabledIndices[0];
    } else if (event.key === 'End') {
      nextIndex = enabledIndices[enabledIndices.length - 1];
    }

    if (nextIndex !== null) {
      event.preventDefault();
      onChange(tabs[nextIndex].id);
      tabRefs.current[nextIndex]?.focus();
    }
  };

  return (
    <div
      role="tablist"
      aria-label={ariaLabel}
      data-testid={testId}
      className={`${wrap ? 'flex flex-wrap sm:flex-nowrap sm:overflow-x-auto sm:overflow-y-hidden' : 'flex flex-nowrap overflow-x-auto overflow-y-hidden [scrollbar-width:thin]'} items-center gap-1 border-b border-zinc-200 ${className}`.trim()}
    >
      {tabs.map((tab, index) => {
        const active = tab.id === activeId;
        const badgeTone = tab.badgeTone ?? 'neutral';
        return (
          <button
            key={tab.id}
            ref={(el) => {
              tabRefs.current[index] = el;
            }}
            type="button"
            role="tab"
            id={idPrefix ? `${idPrefix}-tab-${tab.id}` : undefined}
            aria-controls={idPrefix ? `${idPrefix}-panel-${tab.id}` : undefined}
            aria-selected={active}
            tabIndex={active ? 0 : -1}
            disabled={tab.disabled}
            data-testid={testId ? `${testId}-${tab.id}` : undefined}
            onClick={() => {
              if (!tab.disabled && tab.id !== activeId) {
                onChange(tab.id);
              }
            }}
            onKeyDown={(event) => handleKeyDown(event, index)}
            className={`inline-flex shrink-0 items-center gap-1.5 whitespace-nowrap border-b-2 ${wrap ? 'px-2.5 py-2 text-xs sm:px-3 sm:text-sm' : 'px-3 py-2 text-sm'} transition-colors focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-od-accent disabled:pointer-events-none disabled:opacity-45 ${
              active
                ? 'border-od-accent font-semibold text-zinc-950'
                : 'border-transparent font-medium text-zinc-600 hover:border-zinc-300 hover:text-zinc-900'
            }`}
          >
            <span>{metadataLabel(tab, 'label', tab.label)}</span>
            {tab.badge !== undefined && (
              <span
                className={`inline-flex items-center rounded-full px-1.5 py-0.5 text-[11px] font-medium leading-none ${
                  active && badgeTone === 'neutral'
                    ? 'bg-od-accent-soft text-od-accent'
                    : TAB_BADGE_TONES[badgeTone]
                }`}
              >
                {tab.badge}
              </span>
            )}
            {tab.dirty && (
              <span
                aria-hidden="true"
                className="h-1.5 w-1.5 rounded-full bg-amber-500"
              />
            )}
          </button>
        );
      })}
    </div>
  );
}

export interface AdminTabPanelProps extends React.HTMLAttributes<HTMLDivElement> {
  active: boolean;
  id?: string;
  labelledBy?: string;
}

export const AdminTabPanel: React.FC<AdminTabPanelProps> = ({
  active,
  id,
  labelledBy,
  className = '',
  children,
  ...props
}) => (
  <div
    role="tabpanel"
    id={id}
    aria-labelledby={labelledBy}
    hidden={!active}
    className={active ? className : 'hidden'}
    {...props}
  >
    {children}
  </div>
);

export const ADMIN_CONTROL_CLASS =
  'h-9 min-w-0 w-full rounded-md border border-zinc-300 bg-white px-3 text-sm text-zinc-900 placeholder:text-zinc-400 focus:border-od-accent focus:outline-none focus-visible:outline-2 focus-visible:outline-od-accent disabled:bg-zinc-100 disabled:opacity-60';

export const ADMIN_TOOLBAR_INPUT_CLASS =
  'h-9 w-full rounded-md border border-zinc-300 bg-white px-3 text-sm text-zinc-900 placeholder:text-zinc-400 focus:border-od-accent focus:outline-none sm:w-64';

export const ADMIN_TOOLBAR_SELECT_CLASS =
  'h-9 rounded-md border border-zinc-300 bg-white px-2.5 text-sm text-zinc-900 focus:border-od-accent focus:outline-none disabled:bg-zinc-100 disabled:opacity-60';

export const ADMIN_CHECKBOX_CLASS =
  'h-4 w-4 shrink-0 rounded border-zinc-300 accent-od-accent focus-visible:outline-2 focus-visible:outline-od-accent disabled:opacity-50';

export const ADMIN_RELATED_LINK_CLASS =
  'inline-flex items-center rounded-md border border-zinc-200 bg-zinc-50 px-2.5 py-1 text-xs font-medium text-zinc-700 no-underline ' +
  'transition-colors hover:border-zinc-300 hover:bg-zinc-100 hover:text-zinc-950 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-od-accent';

export interface AdminPageHeaderProps {
  eyebrow?: React.ReactNode;
  title: React.ReactNode;
  description?: React.ReactNode;
  actions?: React.ReactNode;
  className?: string;
}

export const AdminPageHeader: React.FC<AdminPageHeaderProps> = ({
  eyebrow,
  title,
  description,
  actions,
  className = '',
}) => (
  <div className={`flex flex-wrap items-start justify-between gap-3 ${className}`.trim()}>
    <div className="min-w-0">
      {eyebrow && (
        <p className="text-xs font-semibold uppercase tracking-widest text-od-accent">
          {eyebrow}
        </p>
      )}
      <h2 className="mt-1 text-2xl font-bold tracking-tight text-zinc-950">{title}</h2>
      {description && <p className="mt-1 text-sm text-zinc-600">{description}</p>}
    </div>
    {actions && <div className="flex flex-wrap items-center gap-2">{actions}</div>}
  </div>
);

export interface AdminEmptyStateProps extends React.HTMLAttributes<HTMLDivElement> {
  action?: React.ReactNode;
}

export const AdminEmptyState: React.FC<AdminEmptyStateProps> = ({
  action,
  className = '',
  children,
  ...props
}) => (
  <div
    className={`rounded-xl border border-dashed border-zinc-200 bg-zinc-50/50 px-4 py-10 text-center text-sm text-zinc-500 ${className}`.trim()}
    {...props}
  >
    <div>{children}</div>
    {action && <div className="mt-3 flex justify-center">{action}</div>}
  </div>
);

export interface AdminSubPanelProps extends React.HTMLAttributes<HTMLElement> {
  as?: 'div' | 'section' | 'fieldset';
  disabled?: boolean;
}

export const AdminSubPanel: React.FC<AdminSubPanelProps> = ({
  as = 'div',
  disabled,
  className = '',
  children,
  ...props
}) => {
  const classes = `m-0 min-w-0 rounded-xl border border-zinc-200 bg-zinc-50/60 p-4 ${className}`.trim();
  if (as === 'fieldset') {
    return (
      <fieldset disabled={disabled} className={classes} {...props}>
        {children}
      </fieldset>
    );
  }
  if (as === 'section') {
    return (
      <section className={classes} {...props}>
        {children}
      </section>
    );
  }
  return (
    <div className={classes} {...props}>
      {children}
    </div>
  );
};
