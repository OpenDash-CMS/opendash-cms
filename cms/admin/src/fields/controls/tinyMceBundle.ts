// Loaded only when a rich text control is mounted. All resources are embedded.
import tinymce from 'tinymce';
import 'tinymce/icons/default/icons.js';
import 'tinymce/themes/silver/theme.js';
import 'tinymce/models/dom/model.js';
import 'tinymce/skins/ui/oxide/skin.js';
import 'tinymce/skins/ui/oxide/content.js';
import 'tinymce/skins/content/default/content.js';
import 'tinymce/plugins/lists';
import 'tinymce/plugins/link';
import 'tinymce/plugins/table';
export default tinymce;

export { registerTinyMceLanguage } from '../../i18n/tinyMceLocale.ts';
