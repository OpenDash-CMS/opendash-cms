import type { ReadingSettings, ReadingSettingsDraft } from '../../api/settings.ts';

export const DEFAULT_POSTS_PER_PAGE = 20;

export function isValidPostsPerPage(value: number | undefined): boolean {
  return typeof value === 'number' && Number.isInteger(value) && value >= 1 && value <= 100;
}

export function parsePostsPerPageInput(raw: string): number {
  const trimmed = raw.trim();
  if (!/^\d+$/.test(trimmed)) return 0;
  return Number(trimmed);
}

export function readingSettingsSnapshot(settings: ReadingSettings): ReadingSettingsDraft {
  return {
    homepage_page_id: settings.homepage_page_id,
    posts_page_id: settings.posts_page_id,
    posts_per_page: settings.posts_per_page,
  };
}

export function sameReadingSettingsDraft(a: ReadingSettingsDraft, b: ReadingSettingsDraft): boolean {
  return (
    a.homepage_page_id === b.homepage_page_id &&
    a.posts_page_id === b.posts_page_id &&
    (a.posts_per_page ?? DEFAULT_POSTS_PER_PAGE) === (b.posts_per_page ?? DEFAULT_POSTS_PER_PAGE)
  );
}
