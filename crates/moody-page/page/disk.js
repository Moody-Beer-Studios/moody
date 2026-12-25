// Where the browser keeps Moody's disk (src/files.rs) between visits: its files and folders by
// their numbers, in an IndexedDB database of this site. Classic script, for the window's worker.

// Opens the database; `null` where the browser keeps nothing (a private window of some).
async function openDisk() {
  const settled = (asked) => new Promise((done, failed) => {
    asked.onsuccess = () => done(asked.result);
    asked.onerror = () => failed(asked.error);
  });
  let db;
  try {
    const asked = indexedDB.open('moody-disk', 1);
    asked.onupgradeneeded = () => asked.result.createObjectStore('nodes');
    db = await settled(asked);
  } catch (e) {
    console.warn('Moody cannot keep files here:', e);
    return null;
  }
  return {
    // Hands every node to `each(id, node)`, one at a time, as together they may be large.
    async read(each) {
      const nodes = db.transaction('nodes').objectStore('nodes');
      for (const id of await settled(nodes.getAllKeys())) each(id, await settled(nodes.get(id)));
    },
    // Writes the nodes and removes those gone, all of it or nothing.
    write(nodes, gone) {
      return new Promise((done, failed) => {
        const all = db.transaction('nodes', 'readwrite'), store = all.objectStore('nodes');
        all.oncomplete = () => done();
        all.onabort = () => failed(all.error ?? new Error('stopped'));
        for (const { id, ...node } of nodes) store.put(node, id);
        for (const id of gone) store.delete(id);
        all.commit?.();
      });
    },
  };
}
