#!/usr/bin/env python3
"""Validate OpenDash React Admin Style A design tokens, primitives, and CSS layer rules.

Python 3.11+ standard library only. Run standalone or via cms/scripts/check-standards.py:
    python3 cms/scripts/check_admin_style_a.py
    python3 cms/scripts/check_admin_style_a.py --self-test
"""

from __future__ import annotations

import argparse
from pathlib import Path
import re
import subprocess
import sys
import tempfile

BASELINE_FEATURE_DIRS: frozenset[str] = frozenset()

FROZEN_BTN_CLASS_CAPS: dict[str, int] = {}

FROZEN_DARK_BG_CAPS: dict[str, int] = {}

ALLOWED_RAW_FILE_INPUTS: dict[str, int] = {
    'cms/admin/src/components/UploadFileButton.tsx': 1,
    'cms/admin/src/features/media/MediaLibraryPage.tsx': 1,
    'cms/admin/src/features/media/MediaDetailsPanel.tsx': 1,
}

STRICT_OPT_IN_MARKERS = ('AdminPageHeader', 'AdminSubPanel', 'ModalDialogHeader')
LAYER_HEADER = '@layer theme, base, legacy, components, utilities;'

OFF_PALETTE_RE = re.compile(
    r'\b(?:(?:bg|text|border|ring|outline|accent)-(?:indigo|violet|purple)-\d+'
    r'|bg-blue-(?:500|600|700)|text-blue-600)\b'
)
FEATURE_SKY_RE = re.compile(r'\b(?:bg|text)-sky-600\b')
FIELDS_SKY_RE = re.compile(r'\b[a-z-]+-sky-\d+\b')
DARK_CTA_BG_RE = re.compile(r'(?<!:)\bbg-(?:zinc-900|zinc-950|slate-900|neutral-900)\b(?!/)')
LEGACY_BTN_RE = re.compile(r'\bbtn-(?:primary|secondary|danger)\b')
FILE_TYPE_RE = re.compile(r'\btype\s*=\s*["\']file["\']')
CHECKBOX_RADIO_TYPE_RE = re.compile(r'\btype\s*=\s*["\'](?:checkbox|radio)["\']')
ROLE_WIDGET_RE = re.compile(r'\brole\s*=\s*["\'](?:tab|switch|menuitem|option|combobox|radio)["\']')
NESTED_BOX_TAGS = ('div', 'section', 'article', 'form', 'fieldset', 'aside', 'details', 'li', 'ul', 'p')
ROUNDED_XL_RE = re.compile(r'\brounded-xl\b')
BOX_BORDER_RE = re.compile(r'\b(?:border-zinc-200|border-od-accent)\b')

# Canvas #fafafa routes, standalone auth, table wrappers, and IDE/visual-preview allowlist.
ALLOWED_FLAT_UI_BOX_FILES: frozenset[str] = frozenset({
    'cms/admin/src/features/cloud-library/CloudLibraryBrowser.tsx',
    'cms/admin/src/features/cloud-library/CloudTemplatePreviewModal.tsx',
    'cms/admin/src/features/commerce/ProductCommerceCard.tsx',
    'cms/admin/src/features/content/EntryListMobileCards.tsx',
    'cms/admin/src/features/content/EntryListPage.tsx',
    'cms/admin/src/features/dashboard/DashboardActivityCard.tsx',
    'cms/admin/src/features/dashboard/DashboardQuickDraftCard.tsx',
    'cms/admin/src/features/dashboard/DashboardRecentEntriesCard.tsx',
    'cms/admin/src/features/dashboard/DashboardWidgets.tsx',
    'cms/admin/src/features/dashboard/DashboardWidgetsSection.tsx',
    'cms/admin/src/features/editor/EntrySeoPanel.tsx',
    'cms/admin/src/features/editor/PanelRegionRenderer.tsx',
    'cms/admin/src/features/editor/SingleEditHeaderBar.tsx',
    'cms/admin/src/features/editor/SingleEditTranslationsPanel.tsx',
    'cms/admin/src/features/field-groups/FieldGroupEditorPage.tsx',
    'cms/admin/src/features/media/MediaLibraryToolbar.tsx',
    'cms/admin/src/features/media/MediaPicker.tsx',
    'cms/admin/src/features/patterns/PatternContentSection.tsx',
    'cms/admin/src/features/patterns/PatternEditorSidebar.tsx',
    'cms/admin/src/features/patterns/PatternEditorWorkspace.tsx',
    'cms/admin/src/features/patterns/PatternListTab.tsx',
    'cms/admin/src/features/patterns/ThemePatternsTab.tsx',
    'cms/admin/src/features/plugins/PluginCodeEditor.tsx',
    'cms/admin/src/features/seo/HomeSearchPreview.tsx',
    'cms/admin/src/features/taxonomy/TermPicker.tsx',
    'cms/admin/src/features/theme-editor/CodeEditorPane.tsx',
    'cms/admin/src/features/theme-editor/CommerceOrder.tsx',
    'cms/admin/src/features/theme-editor/ThemeFileTree.tsx',
    'cms/admin/src/features/themes/InstalledThemesTab.tsx',
    'cms/admin/src/features/users/AuthSecurityForms.tsx',
    'cms/admin/src/features/users/OAuthAuthorizePage.tsx',
})

# Temporary transition list emptied at the end of admin-flat-ui Slice S04.
FROZEN_NESTED_BOX_FILES: frozenset[str] = frozenset({
    'cms/admin/src/features/hub/HubPublisherPage.tsx',
    'cms/admin/src/features/media/MediaVariantsRegenerateCard.tsx',
    'cms/admin/src/features/operations/RestoreJobResult.tsx',
    'cms/admin/src/features/operations/RestorePanel.tsx',
    'cms/admin/src/features/options-pages/OptionsPageFormCard.tsx',
    'cms/admin/src/features/options-pages/OptionsPagesListPage.tsx',
    'cms/admin/src/features/plugins/InstalledPluginCard.tsx',
    'cms/admin/src/features/seo/MetadataDefaults.tsx',
    'cms/admin/src/features/settings/LanguagePacksPanel.tsx',
    'cms/admin/src/features/settings/MultilingualSettingsPage.tsx',
    'cms/admin/src/features/settings/PermalinkDraftPreview.tsx',
    'cms/admin/src/features/settings/PermalinkSettingsPage.tsx',
    'cms/admin/src/features/settings/ReadingSettingsPanel.tsx',
    'cms/admin/src/features/shared/OwnerOptionsForm.tsx',
    'cms/admin/src/features/system/SystemStatus.tsx',
    'cms/admin/src/features/taxonomy/TaxonomyDefinitionsPage.tsx',
    'cms/admin/src/features/taxonomy/TaxonomyPage.tsx',
    'cms/admin/src/features/taxonomy/TaxonomyTermCard.tsx',
    'cms/admin/src/features/taxonomy/TermEditPage.tsx',
    'cms/admin/src/features/themes/ThemeTemplateOverridesTab.tsx',
    'cms/admin/src/features/updates/PackageUpdatesList.tsx',
    'cms/admin/src/features/users/UsersPanel.tsx',
})

DOUBLE_SHADOW_CARD_RE = re.compile(
    r'<(?:section|div|article)\b[^>]*className\s*=\s*["\'{`][^"\'}`]*'
    r'(?:\bbg-white\b[^"\'}`]*\bshadow-(?:2xs|xs|sm|md|lg)\b'
    r'|\bshadow-(?:2xs|xs|sm|md|lg)\b[^"\'}`]*\bbg-white\b)',
    re.DOTALL,
)
MODAL_LITERAL_TITLE_RE = re.compile(
    r'<ModalDialog\b[^>]*\btitle=\{\s*(?:__\((["\'])(.*?)\1\)|(["\'])(.*?)\3)\s*\}',
    re.DOTALL,
)
H_LITERAL_RE = re.compile(
    r'<h([1-4])\b[^>]*>\s*\{\s*(?:__\((["\'])(.*?)\2\)|(["\'])(.*?)\4)\s*\}\s*</h\1>',
    re.DOTALL,
)


def strip_ts_comments(text: str) -> str:
    """Replace // and /* */ comments with spaces/newlines while preserving quotes and line counts."""
    out: list[str] = []
    i = 0
    n = len(text)
    in_single = False
    in_double = False
    in_backtick = False
    in_line_comment = False
    in_block_comment = False

    while i < n:
        ch = text[i]
        nxt = text[i + 1] if i + 1 < n else ''
        if in_line_comment:
            if ch == '\n':
                in_line_comment = False
                out.append('\n')
            else:
                out.append(' ')
            i += 1
            continue
        if in_block_comment:
            if ch == '*' and nxt == '/':
                in_block_comment = False
                out.append('  ')
                i += 2
            else:
                out.append('\n' if ch == '\n' else ' ')
                i += 1
            continue
        if in_single or in_double or in_backtick:
            out.append(ch)
            if ch == '\\' and i + 1 < n:
                out.append(text[i + 1])
                i += 2
                continue
            if in_single and ch == "'":
                in_single = False
            elif in_double and ch == '"':
                in_double = False
            elif in_backtick and ch == '`':
                in_backtick = False
            i += 1
            continue
        if ch == '/' and nxt == '/':
            in_line_comment = True
            out.append('  ')
            i += 2
            continue
        if ch == '/' and nxt == '*':
            in_block_comment = True
            out.append('  ')
            i += 2
            continue
        if ch == "'":
            in_single = True
        elif ch == '"':
            in_double = True
        elif ch == '`':
            in_backtick = True
        out.append(ch)
        i += 1
    return ''.join(out)


def strip_css_comments(text: str) -> str:
    """Replace /* ... */ CSS comments with spaces/newlines while preserving string literals."""
    out: list[str] = []
    i = 0
    n = len(text)
    quote = ''
    in_comment = False
    while i < n:
        ch = text[i]
        nxt = text[i + 1] if i + 1 < n else ''
        if in_comment:
            if ch == '*' and nxt == '/':
                in_comment = False
                out.append('  ')
                i += 2
            else:
                out.append('\n' if ch == '\n' else ' ')
                i += 1
            continue
        if quote:
            out.append(ch)
            if ch == '\\' and i + 1 < n:
                out.append(text[i + 1])
                i += 2
                continue
            if ch == quote:
                quote = ''
            i += 1
            continue
        if ch == '/' and nxt == '*':
            in_comment = True
            out.append('  ')
            i += 2
            continue
        if ch in ("'", '"'):
            quote = ch
        out.append(ch)
        i += 1
    return ''.join(out)


def check_css_layers(path: Path, rel: str) -> list[str]:
    errors: list[str] = []
    cleaned = strip_css_comments(path.read_text(encoding='utf-8'))
    if LAYER_HEADER not in cleaned:
        errors.append(f'{rel}: missing Tailwind v4 layer order header `{LAYER_HEADER}`')
        return errors

    depth = 0
    stmt_start = 0
    in_quote = ''
    for idx, ch in enumerate(cleaned):
        if in_quote:
            if ch == '\\':
                continue
            if ch == in_quote:
                in_quote = ''
            continue
        if ch in ("'", '"'):
            in_quote = ch
        elif ch == '{':
            if depth == 0:
                preamble = cleaned[stmt_start:idx].strip()
                last_stmt = preamble.rsplit(';', 1)[-1].strip()
                if last_stmt and not last_stmt.startswith(('@layer ', '@theme', '@keyframes')):
                    line = cleaned[:idx].count('\n') + 1
                    errors.append(
                        f'{rel}:{line}: top-level CSS rule `{last_stmt[:48]}` must live inside @layer'
                    )
            depth += 1
        elif ch == '}':
            depth = max(0, depth - 1)
            if depth == 0:
                stmt_start = idx + 1
    return errors


def _line_of(text: str, pos: int) -> int:
    return text[:pos].count('\n') + 1


def _feature_dir_name(rel: str) -> str | None:
    prefix = 'cms/admin/src/features/'
    if not rel.startswith(prefix):
        return None
    rest = rel[len(prefix):]
    return rest.split('/', 1)[0] if '/' in rest else None


def iter_jsx_opening_tags(code: str, tag_names: tuple[str, ...]):
    """Yield (tag, start_pos, attrs) for JSX opening tags without stopping at `>` inside `{...}`."""
    pat = re.compile(r'<(' + '|'.join(tag_names) + r')\b')
    n = len(code)
    for m in pat.finditer(code):
        end = m.end()
        if end < n and code[end] not in ' \t\r\n/>':
            continue
        i = end
        brace = 0
        quote = ''
        while i < n:
            ch = code[i]
            if quote:
                if ch == '\\' and i + 1 < n:
                    i += 2
                    continue
                if ch == quote:
                    quote = ''
                i += 1
                continue
            if ch in ('"', "'", '`'):
                quote = ch
            elif ch == '{':
                brace += 1
            elif ch == '}':
                brace = max(0, brace - 1)
            elif ch == '>' and brace == 0:
                yield m.group(1), m.start(), code[end:i]
                break
            i += 1


def check_admin_style_a(root: Path) -> list[str]:
    admin = root / 'cms' / 'admin' / 'src'
    if not admin.is_dir():
        return []

    errors: list[str] = []

    css_targets: list[Path] = []
    styles_css = admin / 'styles.css'
    if styles_css.is_file():
        css_targets.append(styles_css)
    features_dir = admin / 'features'
    if features_dir.is_dir():
        css_targets.extend(sorted(features_dir.rglob('*.css')))
    for css_path in css_targets:
        rel = css_path.relative_to(root).as_posix()
        raw_css = strip_css_comments(css_path.read_text(encoding='utf-8'))
        if re.search(r'\.od-input\b', raw_css):
            errors.append(f'{rel}: remove orphaned `.od-input` class (use AdminPrimitives control classes)')
        errors.extend(check_css_layers(css_path, rel))

    for ts_path in sorted(admin.rglob('*')):
        if not ts_path.is_file() or ts_path.suffix not in {'.ts', '.tsx'}:
            continue
        rel = ts_path.relative_to(root).as_posix()
        code = strip_ts_comments(ts_path.read_text(encoding='utf-8'))
        rel_in_admin = ts_path.relative_to(admin).as_posix()
        top_dir = rel_in_admin.split('/', 1)[0]

        for m in re.finditer(r'\bod-input\b', code):
            errors.append(
                f'{rel}:{_line_of(code, m.start())}: banned orphaned `.od-input`; use `ADMIN_CONTROL_CLASS` or `ADMIN_TOOLBAR_*_CLASS`'
            )
        for m in re.finditer(r'\bod-legacy-scope\b', code):
            errors.append(
                f'{rel}:{_line_of(code, m.start())}: banned `.od-legacy-scope`; migrate UI to Style A primitives'
            )

        btn_matches = list(LEGACY_BTN_RE.finditer(code))
        btn_cap = FROZEN_BTN_CLASS_CAPS.get(rel, 0)
        if len(btn_matches) > btn_cap:
            errors.append(
                f'{rel}:{_line_of(code, btn_matches[0].start())}: banned legacy `{btn_matches[0].group(0)}` ({len(btn_matches)} > cap {btn_cap}); use `AdminButton`'
            )

        if top_dir in {'features', 'shell', 'components', 'studio', 'fields'}:
            for m in OFF_PALETTE_RE.finditer(code):
                errors.append(
                    f'{rel}:{_line_of(code, m.start())}: off-palette Style A color `{m.group(0)}`; use `od-accent` and `zinc-*`'
                )
        if top_dir in {'features', 'shell', 'components'}:
            for m in FEATURE_SKY_RE.finditer(code):
                errors.append(
                    f'{rel}:{_line_of(code, m.start())}: off-palette Style A color `{m.group(0)}`; use `od-accent` and `zinc-*`'
                )
        if top_dir == 'fields':
            for m in FIELDS_SKY_RE.finditer(code):
                errors.append(
                    f'{rel}:{_line_of(code, m.start())}: off-palette Style A color `{m.group(0)}`; use `od-accent` and `zinc-*`'
                )
            for m in re.finditer(r'\bSTUDIO_INPUT_CLASS\b', code):
                errors.append(
                    f'{rel}:{_line_of(code, m.start())}: banned `STUDIO_INPUT_CLASS` inside `fields/`; use `fieldControlTheme` variant helpers'
                )

        if top_dir == 'features':
            dark_matches = list(DARK_CTA_BG_RE.finditer(code))
            dark_cap = FROZEN_DARK_BG_CAPS.get(rel, 0)
            if len(dark_matches) > dark_cap:
                errors.append(
                    f'{rel}:{_line_of(code, dark_matches[0].start())}: banned dark surface `{dark_matches[0].group(0)}` in feature ({len(dark_matches)} > cap {dark_cap}); use Style A `AdminButton` / `AdminTabs`'
                )

        all_tags = list(iter_jsx_opening_tags(code, NESTED_BOX_TAGS + ('input', 'button', 'select', 'textarea')))
        tags = [item for item in all_tags if item[0] in ('input', 'button', 'select', 'textarea', 'fieldset')]
        file_matches = [pos for tag, pos, attrs in tags if tag == 'input' and FILE_TYPE_RE.search(attrs)]
        file_cap = ALLOWED_RAW_FILE_INPUTS.get(rel, 0)
        if len(file_matches) > file_cap:
            errors.append(
                f'{rel}:{_line_of(code, file_matches[0])}: raw `<input type="file">` forbidden outside `UploadFileButton`'
            )

        for mm in MODAL_LITERAL_TITLE_RE.finditer(code):
            modal_title = (mm.group(2) or mm.group(4) or '').strip()
            snippet = code[mm.end():mm.end() + 500]
            hm = H_LITERAL_RE.search(snippet)
            if hm and (hm.group(3) or hm.group(5) or '').strip() == modal_title:
                window = code[mm.end():mm.end() + 900]
                if 'ModalDialogHeader' not in window and not re.search(r'aria-label\s*=\s*\{?\s*(?:__\(["\']Close["\']\)|["\']Close["\'])', window):
                    errors.append(
                        f'{rel}:{_line_of(code, mm.start())}: `<ModalDialog>` duplicates raw heading `{modal_title}` without `ModalDialogHeader` or close button'
                    )

        feat_dir = _feature_dir_name(rel)
        is_new_feature_dir = feat_dir is not None and feat_dir not in BASELINE_FEATURE_DIRS
        is_strict_opt_in = feat_dir is not None and any(marker in code for marker in STRICT_OPT_IN_MARKERS)
        if (is_new_feature_dir or is_strict_opt_in or top_dir == 'fields') and ts_path.suffix == '.tsx':
            for tag, pos, attrs in tags:
                if tag != 'input' or not CHECKBOX_RADIO_TYPE_RE.search(attrs):
                    continue
                allowed_field_helper = top_dir == 'fields' and ('fieldCheckboxClass' in attrs or 'fieldRadioClass' in attrs)
                if 'accent-od-accent' not in attrs and 'ADMIN_CHECKBOX_CLASS' not in attrs and not allowed_field_helper:
                    errors.append(
                        f'{rel}:{_line_of(code, pos)}: checkbox/radio must include `accent-od-accent` or `ADMIN_CHECKBOX_CLASS`'
                    )
        if (is_new_feature_dir or is_strict_opt_in) and ts_path.suffix == '.tsx':
            for tag, pos, attrs in tags:
                if tag == 'button' and not ROLE_WIDGET_RE.search(attrs):
                    errors.append(
                        f'{rel}:{_line_of(code, pos)}: raw `<button>` in strict Style A module; use `AdminButton`, `AdminLinkButton`, or `UploadFileButton`'
                    )
                elif tag in ('select', 'textarea') and 'className=' not in attrs:
                    errors.append(
                        f'{rel}:{_line_of(code, pos)}: `<{tag}>` must set Style A `className`'
                    )
                elif tag == 'fieldset' and 'border-0' not in attrs and 'border-zinc-' not in attrs:
                    errors.append(
                        f'{rel}:{_line_of(code, pos)}: `<fieldset>` must reset borders (`border-0`) or use `AdminSubPanel as="fieldset"`'
                    )
            for dm in DOUBLE_SHADOW_CARD_RE.finditer(code):
                errors.append(
                    f'{rel}:{_line_of(code, dm.start())}: avoid nested `bg-white shadow-*` cards inside `.od-admin-card`; use flat `border-t` divider or `AdminSubPanel`'
                )

        if (
            top_dir == 'features'
            and ts_path.suffix == '.tsx'
            and rel not in ALLOWED_FLAT_UI_BOX_FILES
            and rel not in FROZEN_NESTED_BOX_FILES
        ):
            for tag, pos, attrs in all_tags:
                if tag not in NESTED_BOX_TAGS or 'className=' not in attrs:
                    continue
                if not (ROUNDED_XL_RE.search(attrs) and BOX_BORDER_RE.search(attrs)):
                    continue
                if 'border-dashed' in attrs:
                    continue
                if 'overflow-x-auto' in attrs and '<table' in code[pos:pos + 600]:
                    continue
                errors.append(
                    f'{rel}:{_line_of(code, pos)}: avoid nested `rounded-xl border` box `<{tag}>` inside `.od-admin-card`; use flat `border-t` / `divide-y` or `AdminSubPanel`'
                )

    return errors


def self_test() -> None:
    assert not BASELINE_FEATURE_DIRS, 'BASELINE_FEATURE_DIRS must remain empty'
    with tempfile.TemporaryDirectory(prefix='opendash-style-a-') as folder:
        root = Path(folder)
        clean_files = {
            'cms/admin/src/styles.css': (
                '@layer theme, base, legacy, components, utilities;\n'
                '@layer components { .od-ok { color: #09090b; } }\n'
            ),
            'cms/admin/src/components/UploadFileButton.tsx': '<input type="file" />\n',
            'cms/admin/src/features/catalog/Panel.tsx': (
                'import { AdminButton, AdminPageHeader, ADMIN_CHECKBOX_CLASS, ADMIN_CONTROL_CLASS } from "../../components/AdminPrimitives";\n'
                'export function Panel() {\n'
                '  return <div><AdminPageHeader title="Items" /><AdminButton>Save</AdminButton>'
                '<input type="checkbox" onChange={e => void e} className={ADMIN_CHECKBOX_CLASS} />'
                '<select onChange={e => void e} className={ADMIN_CONTROL_CLASS} />'
                '<fieldset className="m-0 min-w-0 border-0 p-0" />'
                '<div className="overflow-x-auto rounded-xl border border-zinc-200"><table /></div></div>;\n'
                '}\n'
            ),
            'cms/admin/src/fields/controls/Sample.tsx': (
                'import { fieldCheckboxClass, fieldInputClass } from "../fieldControlTheme";\n'
                'export function Sample() {\n'
                '  return <div><input className={fieldInputClass("admin")} />'
                '<input type="checkbox" className={fieldCheckboxClass("admin")} />'
                '<button type="button">Micro</button></div>;\n'
                '}\n'
            ),
        }
        for rel, content in clean_files.items():
            p = root / rel
            p.parent.mkdir(parents=True, exist_ok=True)
            p.write_text(content, encoding='utf-8')

        cmd = [sys.executable, str(Path(__file__).resolve()), '--root', str(root)]

        def run(expected: int, needle: str) -> None:
            res = subprocess.run(cmd, capture_output=True, text=True, encoding='utf-8')
            assert res.returncode == expected, res.stdout + res.stderr
            assert needle in (res.stdout + res.stderr), res.stdout + res.stderr

        run(0, 'PASS: Admin Style A')

        mutations = [
            ('cms/admin/src/features/catalog/Panel.tsx', '<input className="od-input" />', 'banned orphaned `.od-input`'),
            ('cms/admin/src/features/catalog/Panel.tsx', '<div className="od-legacy-scope" />', 'banned `.od-legacy-scope`'),
            ('cms/admin/src/features/catalog/Panel.tsx', '<div className="bg-indigo-600" />', 'off-palette Style A color'),
            ('cms/admin/src/features/catalog/Panel.tsx', '<div className="bg-zinc-900" />', 'banned dark surface'),
            ('cms/admin/src/features/catalog/Panel.tsx', '<input type="file" />', 'raw `<input type="file">`'),
            ('cms/admin/src/styles.css', '@layer theme, base, legacy, components, utilities;\n.unlayered { color: red; }\n', 'must live inside @layer'),
            ('cms/admin/src/features/catalog/Panel.tsx', '<ModalDialog title={__("Edit Item")} onClose={close}>\n<h3>{__("Edit Item")}</h3>\n</ModalDialog>', 'duplicates raw heading'),
            ('cms/admin/src/features/catalog/Panel.tsx', '<input type="checkbox" />', 'accent-od-accent'),
            ('cms/admin/src/features/catalog/Panel.tsx', '<button type="button">Raw</button>', 'raw `<button>`'),
            ('cms/admin/src/features/catalog/Panel.tsx', '<section className="rounded-xl bg-white p-4 shadow-2xs" />', 'avoid nested `bg-white shadow-*` cards'),
            ('cms/admin/src/features/catalog/Panel.tsx', '<select />', 'must set Style A `className`'),
            ('cms/admin/src/features/catalog/Panel.tsx', '<fieldset><legend>X</legend></fieldset>', 'must reset borders'),
            ('cms/admin/src/fields/controls/Sample.tsx', '<div className="outline-sky-600" />', 'off-palette Style A color'),
            ('cms/admin/src/fields/controls/Sample.tsx', '<input className={STUDIO_INPUT_CLASS} />', 'banned `STUDIO_INPUT_CLASS` inside `fields/`'),
            ('cms/admin/src/fields/controls/Sample.tsx', '<input type="checkbox" />', 'accent-od-accent'),
            ('cms/admin/src/features/catalog/Panel.tsx', '<select onChange={e => void e} />', 'must set Style A `className`'),
            ('cms/admin/src/features/catalog/Panel.tsx', '<input onChange={e => void e} type="checkbox" />', 'accent-od-accent'),
            ('cms/admin/src/features/catalog/Panel.tsx', '<input onChange={e => void e} type="file" />', 'raw `<input type="file">`'),
            ('cms/admin/src/features/catalog/Panel.tsx', '<form className="rounded-xl border border-zinc-200 bg-zinc-50 p-4" />', 'avoid nested `rounded-xl border` box `<form>`'),
            ('cms/admin/src/features/catalog/Panel.tsx', '<div className={`rounded-xl border ${active ? "border-od-accent" : "border-zinc-200"}`} />', 'avoid nested `rounded-xl border` box `<div>`'),
            ('cms/admin/src/features/catalog/Panel.tsx', '<div className="overflow-x-auto rounded-xl border border-zinc-200 p-4"><svg /></div>', 'avoid nested `rounded-xl border` box `<div>`'),
        ]
        for rel, bad_src, needle in mutations:
            p = root / rel
            old = p.read_text(encoding='utf-8')
            p.write_text(bad_src, encoding='utf-8')
            run(1, needle)
            p.write_text(old, encoding='utf-8')

        run(0, 'PASS: Admin Style A')
    print(f'PASS: Admin Style A check rejects all {len(mutations)} style regression fixtures')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--root', type=Path, default=Path(__file__).resolve().parents[2])
    parser.add_argument('--self-test', action='store_true')
    args = parser.parse_args()
    if args.self_test:
        self_test()
    else:
        errs = check_admin_style_a(args.root.resolve())
        print('\n'.join(errs) if errs else 'PASS: Admin Style A rules clean')
        raise SystemExit(bool(errs))
