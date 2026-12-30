exec(open('../rep.local.py').read())
p='lib/history/controller.test.ts'
s=open(p,encoding='utf8').read()
a=s.index('  it("leert die Historie'); b=s.index('  it("hat nach dem Öffnen')
s=s[:a]+'''  it("nimmt das Öffnen und ein neues Projekt als einen Schritt zurück", () => {
    const store = setup();
    store.set(projectNameAtom, "Meins");
    store.set(projectFilePathAtom, "C:/meins.elamx");
    setAngle(store, 30);
    // Straight away and in a field: still a step of its own.
    inField = true;
    const file = emptyProject();
    file.laminates = [{ ...file.laminates[0], id: "from-file" }];
    store.set(loadProjectAtom, file);
    store.set(projectNameAtom, "Datei");
    store.set(projectFilePathAtom, "C:/datei.elamx");
    expect(store.get(historyAtom)!.past).toHaveLength(2);

    expect(undoProject()).toBe(true);
    expect(angle(store)).toBe(30);
    // Saving now must write to the file this work came from.
    expect(store.get(projectNameAtom)).toBe("Meins");
    expect(store.get(projectFilePathAtom)).toBe("C:/meins.elamx");
    expect(redoProject()).toBe(true);
    expect(store.get(laminateIdsAtom)).toEqual(["from-file"]);
    expect(store.get(projectFilePathAtom)).toBe("C:/datei.elamx");
    undoProject();

    store.set(newProjectAtom);
    expect(angle(store)).toBe(0);
    expect(store.get(projectFilePathAtom)).toBeNull();
    undoProject();
    expect(angle(store)).toBe(30);
    expect(store.get(projectFilePathAtom)).toBe("C:/meins.elamx");
    undoProject();
    expect(angle(store)).toBe(0);
  });

'''+s[b:]
s=s.replace('it("hat nach dem Öffnen einer Datei nichts rückgängig zu machen"','it("hat nach dem Öffnen einer Datei genau diesen Schritt"').replace('''    expect(store.get(historyAtom)?.past).toHaveLength(0);
    expect(undoProject()).toBe(false);
  });
});''','''    store.get(laminateConfigFamily("from-file"));
    expect(store.get(historyAtom)?.past).toHaveLength(2);
    expect(undoProject()).toBe(true);
    expect(angle(store)).toBe(30);
  });
});''')
s=s.replace('import { emptyProject, loadProjectAtom, newProjectAtom, projectSnapshotV2Atom }','import {\n  emptyProject,\n  loadProjectAtom,\n  newProjectAtom,\n  projectFilePathAtom,\n  projectNameAtom,\n  projectSnapshotV2Atom,\n}').replace('import { laminateConfigFamily }','import { laminateConfigFamily, laminateIdsAtom }')
open(p,'w',encoding='utf8',newline='\n').write(s)
