/** Test-only React harness: same production provider/editors, controllable refresh/replacement. */
import { build } from 'esbuild';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
if (!process.argv[2]) throw Error('Expected output .js path');
await build({ stdin: { loader: 'tsx', resolveDir: fileURLToPath(new URL('../src', import.meta.url)), contents: `
import React, {useState} from 'react';
import {createRoot} from 'react-dom/client';
import {I18nProvider, useI18n} from './i18n/index.tsx';
import {requestJson} from './api/client.ts';
import {TinyMceEditor} from './fields/controls/TinyMceEditor.tsx';
import {MixedBodyEditor} from './features/editor/MixedBodyEditor.tsx';
const load = () => requestJson('/api/i18n/admin', {defaultErrorMessage:'Fixture bootstrap failed'});
function Fixture() {
 const {refreshBootstrap, uiLocale} = useI18n();
 const [plain,setPlain] = useState('<p>Plain initial</p>');
 const [mixed,setMixed] = useState('<!-- od:core/text {"id":"locale-text"} --><p>Mixed initial</p><!-- /od:core/text -->');
 const [authority,setAuthority] = useState(0);
 return <main><button id="refresh" onClick={refreshBootstrap}>Refresh locale</button>
 <button id="replace" onClick={() => {setPlain('<p>Authoritative replacement</p>'); setMixed('<p>Mixed replacement</p>');}}>Replace values</button>
 <button id="new-authority" onClick={() => {setAuthority(n=>n+1);setPlain('<p>New actor value</p>');}}>Change authority</button>
 <output id="locale">{uiLocale}</output><pre id="plain-value">{plain}</pre><pre id="mixed-value">{mixed}</pre>
 <section id="plain"><TinyMceEditor key={authority} value={plain} label="Fixture plain" onChange={setPlain}/></section>
 <section id="mixed"><MixedBodyEditor key={authority} value={mixed} scopeKey={'fixture:'+authority} onChange={setMixed} disabled={false} csrfToken={null}/></section></main>;
}
createRoot(document.getElementById('root')!).render(<I18nProvider loadBootstrap={load}><Fixture/></I18nProvider>);
` }, outfile: path.resolve(process.argv[2]), bundle: true, platform: 'browser', format: 'iife', target: 'es2022', jsx: 'automatic', logLevel: 'warning' });
