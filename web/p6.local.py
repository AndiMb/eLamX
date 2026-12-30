exec(open('../rep.local.py').read())
rep('store/projectAtoms.ts',('''/** Counts the projects opened in this session - a file, or a new one. The
 *  undo history listens to it: what was done to the previous project cannot
 *  be undone into this one. */
export const projectGenerationAtom = atom(0);
''','''/** Which of the projects opened in this session - files, or new ones - is
 *  the current one. */
const documentAtom = atom(0);

/** Where the projects opened before came from, by their number. Opening is a
 *  step like any other and can be undone; saving must then write to the file
 *  the work came back from, not to the one that was opened over it. */
const leftDocumentsAtom = atom<Record<number, { name: string; filePath: string | null }>>({});

/** Moves to another document, remembering where the current one belongs. */
const switchDocumentAtom = atom(null, (get, set, to: number) => {
  const from = get(documentAtom);
  if (from === to) return;
  const left = { ...get(leftDocumentsAtom), [from]: { name: get(projectNameAtom), filePath: get(projectFilePathAtom) } };
  set(leftDocumentsAtom, left);
  set(documentAtom, to);
  // What an import could not use is about the file it read.
  set(importNoticesAtom, []);
  if (left[to]) {
    set(projectNameAtom, left[to].name);
    set(projectFilePathAtom, left[to].filePath);
  }
});
'''),('''export const loadProjectAtom = atom(null, (get, set, project: ProjectSnapshot) => {
''','''export const loadProjectAtom = atom(null, (get, set, project: ProjectSnapshot) => {
  set(switchDocumentAtom, Math.max(get(documentAtom), ...Object.keys(get(leftDocumentsAtom)).map(Number)) + 1);
'''),('''    project.laminates.map((l) => l.id),
  );
  set(projectGenerationAtom, (n) => n + 1);
''','''    project.laminates.map((l) => l.id),
  );
'''),('''for putting back: every module''','''for putting back: every module'''),('''/** One laminate's analysis''','''/** One laminate's analysis'''),(''' * the file path, the project name, what is selected and shown.
 */
export interface ProjectSnapshotV2 {
''',''' * what is selected and shown. The file path and the project's name stay out as
 * well; only which opened project it is belongs to it (`document`).
 */
export interface ProjectSnapshotV2 {
  document: number;
'''),('''  return {
    materials: get(materialsAtom),
    fibres: get(fibresAtom),
    matrices: get(matricesAtom),
    laminates: ids.map((id)''','''  return {
    document: get(documentAtom),
    materials: get(materialsAtom),
    fibres: get(fibresAtom),
    matrices: get(matricesAtom),
    laminates: ids.map((id)'''),(''' * And it leaves the session alone - file path, project name, what is shown,
 * the import notices - because an undo changes the project, not where it
 * came from.
 */''',''' * And it leaves the session alone - file path, project name, what is shown -
 * unless it goes back over the opening of a file.
 */'''),('''snapshot: ProjectSnapshotV2) => {
''','''snapshot: ProjectSnapshotV2) => {
  set(switchDocumentAtom, snapshot.document);
'''))
p='lib/history/controller.ts'
rep(p,('  projectGenerationAtom,\n',''),('''  const reset = () =>
    store.set(historyAtom, initialHistory(store.get(projectSnapshotV2Atom), controller.now()));

''',''),('''    const change = describeChange(previous, next);
    const labelled = controller.label !== null;
    store.set(
      historyAtom,
      record(state, next, {
        label: controller.label ?? change.label,
        path: labelled ? `step:${controller.sequence}` : change.path,
        now: controller.now(),
        windowMs: labelled || controller.fieldActive() ? Infinity : COALESCE_MS,
      }),
    );
  };

  reset();''','''    // Another file is a step of its own, whatever was being typed.
    const opened = next.document !== previous.document;
    const change = opened ? { label: t("history.label.opened"), path: `document:${next.document}` } : describeChange(previous, next);
    const labelled = controller.label !== null;
    store.set(
      historyAtom,
      record(state, next, {
        label: controller.label ?? change.label,
        path: labelled ? `step:${controller.sequence}` : change.path,
        now: controller.now(),
        windowMs: labelled || controller.fieldActive() ? Infinity : COALESCE_MS,
      }),
    );
    if (opened) checkpointHistory();
  };

  store.set(historyAtom, initialHistory(store.get(projectSnapshotV2Atom), controller.now()));'''),('''  // A new document starts a new history - after its content is in, so the
  // starting point is the document and not what was open before.
  const stopGeneration = store.sub(projectGenerationAtom, reset);
  return () => {
    stopProject();
    stopGeneration();
''','''  return () => {
    stopProject();
'''),('import { isTextField }','import { t } from "../../i18n";\nimport { isTextField }'))
rep('components/ProjectActions.tsx',('''    // Asked, because it is the one change undo cannot take back: a new
    // project starts a new history.
    if (!window.confirm(t("command.newProject.confirm"))) return;
    setError(null);
    newProject();
''','''    setError(null);
    historyStep(t("command.newProject"), () => newProject());
    setOpened(t("project.started"));
'''),('''        loadProject(await importProject(project.xml, formatOf(project.name)));
        setProjectName(project.name);''','''        const read = await importProject(project.xml, formatOf(project.name));
        historyStep(t("history.label.opened"), () => loadProject(read));
        setOpened(t("project.opened", { name: project.name }));
        setProjectName(project.name);'''),('[loadProject, setProjectName, setFilePath, setStarted, navigate],','[loadProject, setOpened, setProjectName, setFilePath, setStarted, navigate, t],'),
('[newProject, setStarted, navigate, t]','[newProject, setOpened, setStarted, navigate, t]'),
('  const [busy, setBusy] = useState(false);','''  // What was just opened, for as long as that is the last step taken: the work
  // it replaced is one press away.
  const history = useAtomValue(historyAtom);
  const [openedAt, setOpenedAt] = useState<{ text: string; depth: number } | null>(null);
  const setOpened = useCallback((text: string) => setOpenedAt({ text, depth: store.get(historyAtom)?.past.length ?? 0 }), [store]);
  const opened = openedAt && history && openedAt.depth > 0 && history.past.length === openedAt.depth ? openedAt.text : null;
  const [busy, setBusy] = useState(false);'''),('  const navigate = useNavigate();','  const store = useStore();\n  const navigate = useNavigate();'),
('{notices.length > 0 && !error && (','{(notices.length > 0 || opened) && !error && ('),
('''          <strong>{t("project.notices.title")}</strong>
''','''          {opened && (
            <span className="project-opened">
              {opened}{" "}
              <button type="button" onClick={() => undoProject()}>
                <Undo2 size={16} aria-hidden="true" /> {t("command.undo")}
              </button>
            </span>
          )}
          {notices.length > 0 && <strong>{t("project.notices.title")}</strong>}
'''),('''onClick={() => setNotices([])}''','''onClick={() => (setNotices([]), setOpenedAt(null))}'''),('import { FolderOpen, Save }','import { FolderOpen, Save, Undo2 }'),('useAtom, useAtomValue, useSetAtom }','useAtom, useAtomValue, useSetAtom, useStore }'),('import { registerCommand } from "../lib/commands";','import { registerCommand } from "../lib/commands";\nimport { historyAtom, historyStep, undoProject } from "../lib/history";'))
import re
for f,o,s,op,x in (('de','Projekt geöffnet','Neues Projekt begonnen.','„{name}“ geöffnet.','0'),('en','Project opened','New project started.','“{name}” opened.','0')):
    p=f'i18n/{f}.ts'; q=open(p,encoding='utf8').read()
    q=re.sub(r'  "command.newProject.confirm": .*\n','',q)
    q=q.replace('  "history.label.project":',f'  "history.label.opened": "{o}",\n  "project.opened": "{op}",\n  "project.started": "{s}",\n  "history.label.project":',1)
    open(p,'w',encoding='utf8',newline='\n').write(q)
# a page about something that is gone leads to the start
for p in ('routes/LaminatePage.tsx','routes/ModulePage.tsx'):
    q=open(p,encoding='utf8').read()
    q=q.replace('return <p className="empty-note">{t("laminate.notFound")}</p>;','return <Navigate to="/" replace />;')
    open(p,'w',encoding='utf8',newline='\n').write(q)
