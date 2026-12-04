import type { EditorManager } from 'tinymce';
import messages from './tinyMceMessages.json';
import { __ } from './index.tsx';

/** A declared finite Core msgid table, also consumed by extraction/strict checks. */
export function registerTinyMceLanguage(tiny: EditorManager, locale: string): string {
  tiny.addI18n(locale, Object.fromEntries(Object.keys(messages.messages).map(msgid => [msgid, __(msgid)])));
  return locale;
}
