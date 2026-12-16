import React, { useState } from 'react';
import { getStudioTargets, type StudioTargetItem } from '../../api/studio.ts';
import { AdminAlert, AdminButton } from '../../components/AdminPrimitives.tsx';
import { useI18n } from '../../i18n/index.tsx';

export function resolveBlogArchiveTargetKey(targets: readonly StudioTargetItem[]): string {
  const byKey = new Map(targets.map(item => [item.canonical_target_key, item]));
  const postArchive = byKey.get('archive:type:post');
  if (postArchive) {
    if (postArchive.override_id !== null || postArchive.has_theme_source) {
      return 'archive:type:post';
    }
    const inherited = postArchive.inherited_target_key ?? postArchive.effective_source?.target_key;
    if (inherited && byKey.has(inherited)) return inherited;
    return 'archive:type:post';
  }
  return byKey.has('archive') ? 'archive' : 'archive:type:post';
}

export const PostsPageNoticeBanner: React.FC<{
  isAdmin: boolean;
  onNavigateHash: (hash: string) => void;
}> = ({ isAdmin, onNavigateHash }) => {
  const { __ } = useI18n();
  const [openingStudio, setOpeningStudio] = useState(false);

  const openBlogArchiveInStudio = async () => {
    setOpeningStudio(true);
    let targetKey = 'archive:type:post';
    try {
      const res = await getStudioTargets();
      targetKey = resolveBlogArchiveTargetKey(res.items);
    } catch {
      targetKey = 'archive:type:post';
    } finally {
      setOpeningStudio(false);
    }
    onNavigateHash(`#/studio/templates/${encodeURIComponent(targetKey)}`);
  };

  return (
    <AdminAlert
      tone="info"
      role="status"
      data-testid="single-edit-posts-page-banner"
      className="flex flex-wrap items-center justify-between gap-2 text-xs"
    >
      <span>
        {__(
          'This page is assigned as the Posts page in Reading Settings. Its URL renders the Blog archive template instead of Main content; any content here stays safely stored in the database.',
        )}
      </span>
      {isAdmin && (
        <div className="flex flex-wrap items-center gap-1.5">
          <AdminButton
            variant="secondary"
            size="sm"
            loading={openingStudio}
            data-testid="single-edit-posts-page-open-studio"
            onClick={() => void openBlogArchiveInStudio()}
          >
            {__('Edit Blog archive in Studio')}
          </AdminButton>
          <AdminButton
            variant="ghost"
            size="sm"
            data-testid="single-edit-posts-page-reading-settings"
            onClick={() => onNavigateHash('#/studio/reading')}
          >
            {__('Reading Settings')}
          </AdminButton>
        </div>
      )}
    </AdminAlert>
  );
};
