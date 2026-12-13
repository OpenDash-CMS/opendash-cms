import { useRef, useState, type MutableRefObject } from 'react';
import type { EntryBuilderOpen } from '../api/builder.ts';

interface SiteEntry {
  authority: string;
  loadSeqRef: MutableRefObject<number>;
  entryTypeKey: string;
  entryId: number | null;
  entryLocale: string | null;
  entryVersion: number | null;
  entryPublicationStatus: string;
  enabled: boolean;
}

type Link = Pick<EntryBuilderOpen, 'type_key' | 'entry_id' | 'locale' | 'version' | 'public_url'> & {
  authority: string;
  sequence: number;
};

export function useStudioEntryLink(view: SiteEntry) {
  const [link, setLink] = useState<Link | null>(null);
  const latest = useRef(0);
  const current = useRef(view.authority);
  current.current = view.authority;
  const setEntryLink = (input: EntryBuilderOpen | Promise<EntryBuilderOpen> | null, sequence: number) => {
    const live = () => view.loadSeqRef.current === sequence && current.current === view.authority;
    if (!live()) return;
    const request = ++latest.current;
    const accept = (value: EntryBuilderOpen | null) => {
      if (!live() || request !== latest.current) return;
      if (value?.publication_status !== 'published') return setLink(null);
      const { type_key, entry_id, locale, version, public_url } = value;
      setLink({ authority: view.authority, sequence, type_key, entry_id, locale, version, public_url });
    };
    if (input instanceof Promise) {
      setLink(null);
      void input.then(accept).catch(() => accept(null));
    } else accept(input);
  };
  const entryUrl = view.enabled && view.entryPublicationStatus === 'published' && link
    && link.authority === view.authority && link.sequence === view.loadSeqRef.current
    && link.type_key === view.entryTypeKey && link.entry_id === view.entryId
    && link.locale === view.entryLocale && link.version === view.entryVersion
    && link.public_url?.startsWith('/') && !/^\/[\\/]|[\x00-\x1f]/.test(link.public_url)
    ? link.public_url : null;
  return { entryUrl, setEntryLink };
}
