import type { AdminLocaleState } from '../../api/locales.ts';
import { mediaThumbnailUrl } from '../../api/media.ts';
import type { TaxonomyDefinition, TaxonomyTerm } from '../../api/taxonomy.ts';
import { ADMIN_CHECKBOX_CLASS, AdminBadge, AdminButton } from '../../components/AdminPrimitives.tsx';
import { __, _x } from '../../i18n/index.tsx';
import { metadataLabel } from '../../i18n/metadata.ts';

interface TaxonomyTermCardProps {
  term: TaxonomyTerm;
  depth: number;
  definition: TaxonomyDefinition | null;
  byId: Map<number, TaxonomyTerm>;
  localeState: AdminLocaleState;
  admin: boolean;
  busy: boolean;
  loading: boolean;
  csrfToken: string | null;
  selected: boolean;
  checked: boolean;
  editHash: string;
  onToggleChecked: (checked: boolean) => void;
  onEdit: (hash: string) => void;
  onDelete: (term: TaxonomyTerm) => void;
}

/** Style A term list row/card with hierarchy badge, archive link, edit and delete controls. */
export function TaxonomyTermCard({
  term,
  depth,
  definition,
  byId,
  localeState,
  admin,
  busy,
  loading,
  csrfToken,
  selected,
  checked,
  editHash,
  onToggleChecked,
  onEdit,
  onDelete,
}: TaxonomyTermCardProps) {
  return (
    <article
      data-term-id={term.id}
      className={`rounded-xl border px-3.5 py-3 transition-colors ${
        selected ? 'border-od-accent bg-od-accent-soft/20' : 'border-zinc-200 bg-white hover:bg-zinc-50/70'
      }`}
    >
      <div className="flex min-w-0 flex-col gap-2.5">
        <div className="flex min-w-0 items-start gap-3">
          {admin && (
            <input
              type="checkbox"
              disabled={busy || loading}
              className={`${ADMIN_CHECKBOX_CLASS} mt-0.5`}
              aria-label={__('Select {{name}}', { name: term.name })}
              checked={checked}
              onChange={event => onToggleChecked(event.target.checked)}
            />
          )}
          {term.featured_image_media_id && (
            <img
              src={mediaThumbnailUrl(term.featured_image_media_id)}
              alt=""
              className="h-10 w-10 shrink-0 rounded-md border border-zinc-200 bg-zinc-50 object-cover"
            />
          )}
          <div className="min-w-0 flex-1 space-y-0.5">
            <h3 className="break-words text-sm font-semibold text-zinc-950">
              {definition?.hierarchical && depth > 0 && (
                <span aria-hidden="true" className="mr-1 text-zinc-400">
                  {'— '.repeat(Math.min(depth, 7))}
                </span>
              )}
              {term.name}
              {localeState.hasMultipleLocales && term.locale && (
                <span className="ml-2 inline-block align-middle">
                  <AdminBadge tone="neutral">{term.locale}</AdminBadge>
                </span>
              )}
            </h3>
            <p className="break-words text-xs text-zinc-500">
              /{term.slug} · ID #{term.id} · v{term.version}
              {typeof term.sort_order === 'number' && term.sort_order !== 0 ? ` · #${term.sort_order}` : ''}
            </p>
            {term.description && (
              <p className="line-clamp-2 text-xs text-zinc-600">
                {metadataLabel(term, 'description', term.description)}
              </p>
            )}
            {definition?.hierarchical && (
              <p className="text-xs text-zinc-500">
                {term.parent_id === null
                  ? __('Root category')
                  : __('Parent: {{parent}}', {
                      parent: byId.get(term.parent_id)?.name ?? `#${term.parent_id}`,
                    })}{' '}
                {__('· Level')} {depth + 1}
              </p>
            )}
          </div>
        </div>
        <div className="flex flex-wrap items-center justify-end gap-1.5 border-t border-zinc-100 pt-2.5">
          {term.public_url?.startsWith('/') && !term.public_url.startsWith('//') && (
            <a
              className="inline-flex h-8 items-center rounded-md border border-zinc-300 bg-white px-2.5 text-xs font-medium text-zinc-700 transition-colors hover:border-zinc-400 hover:bg-zinc-50 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-od-accent"
              href={term.public_url}
              target="_blank"
              rel="noopener noreferrer"
            >
              {__('View archive')}
            </a>
          )}
          <AdminButton
            variant={selected ? 'primary' : 'secondary'}
            size="sm"
            disabled={busy}
            aria-label={__('Open editor for {{value1}}, ID {{value2}}', {
              value1: term.name,
              value2: term.id,
            })}
            onClick={() => onEdit(editHash)}
          >
            {admin ? _x('Edit', 'multilingual.edit') : __('Extensions')}
          </AdminButton>
          {admin && (
            <AdminButton
              variant="danger"
              size="sm"
              disabled={busy || !csrfToken}
              aria-label={__('Delete {{value1}}, ID {{value2}}', {
                value1: term.name,
                value2: term.id,
              })}
              onClick={() => onDelete(term)}
            >
              {__('Delete')}
            </AdminButton>
          )}
        </div>
      </div>
    </article>
  );
}
