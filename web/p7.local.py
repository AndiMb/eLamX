exec(open('../rep.local.py').read())
import re
rep('routes/LaminatePage.tsx',('''export function LaminatePage() {
  const t = useT();
''','''export function LaminatePage() {
'''),('import { useParams }','import { Navigate, useParams }'),('    return <Navigate','    // Undone, deleted, or of a project that was closed: on to what is there.\n    return <Navigate'))
rep('routes/ModulePage.tsx',('import { useParams }','import { Navigate, useParams }'))
rep('components/ProjectActions.tsx',('  const opened = openedAt &&','''  useEffect(() => {
    if (!openedAt) return;
    const timer = setTimeout(() => setOpenedAt(null), 12_000);
    return () => clearTimeout(timer);
  }, [openedAt]);
  const opened = openedAt &&'''))
rep('App.css',('.project-notice strong {\n  color: inherit;\n}','''.project-notice strong {
  color: inherit;
}

.project-opened {
  display: flex;
  align-items: center;
  gap: var(--s-3);
}'''))
for f in ('de','en'):
    p=f'i18n/{f}.ts'; q=open(p,encoding='utf8').read(); q=re.sub(r'  "laminate.notFound": .*\n','',q); open(p,'w',encoding='utf8',newline='\n').write(q)
