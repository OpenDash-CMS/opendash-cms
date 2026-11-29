/** Small code-native previews stay legible without fetching a rendered website. */
export function StudioBlockWireframe({ kind = '' }: { kind?: string }) {
  const columns = /row|column|grid|list|gallery|feature|pricing|testimonial/.test(kind);
  const media = /image|video|hero|gallery|cover/.test(kind);
  return <svg viewBox="0 0 180 86" className="h-16 w-full rounded bg-zinc-50 text-zinc-300" aria-hidden="true">
    <rect x="8" y="8" width="164" height="70" rx="5" fill="white" stroke="currentColor" />
    {media ? <><rect x="17" y="17" width="63" height="52" rx="3" fill="currentColor" /><path d="m21 62 19-23 15 16 12-9 9 16" fill="none" stroke="white" strokeWidth="3" /></> : null}
    {(columns ? [20, 72, 124] : [media ? 91 : 22]).map((x, index) => <g key={index} fill="currentColor">
      <rect x={x} y="22" width={columns ? 35 : media ? 65 : 95} height="8" rx="2" />
      <rect x={x} y="39" width={columns ? 35 : media ? 55 : 130} height="4" rx="2" />
      <rect x={x} y="50" width={columns ? 29 : media ? 62 : 115} height="4" rx="2" />
      <rect x={x} y="61" width={columns ? 23 : 45} height="5" rx="2" />
    </g>)}
  </svg>;
}
