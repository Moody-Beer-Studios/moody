// Each effect's own window, live, in place of its picture: Moody's code and sound running in the
// browser (crates/moody-web, built into ../live by tools/web.sh --site). One at a time, and not
// together with the clips of hear.js. Without ../live/moody.wasm the page stays as it was.
(async () => {
  const live = "../live/";
  const there = await fetch(live + "moody.wasm", { method: "HEAD" }).then((r) => r.ok, () => false);
  if (!there || !window.AudioWorkletNode || !document.createElement("canvas").getContext("webgl2")) return;
  const settings = await fetch("try.json").then((r) => r.json(), () => ({}));

  let loaded = null;
  const load = () =>
    (loaded ??= new Promise((done, failed) => {
      const script = document.createElement("script");
      script.src = live + "moody.js";
      script.onload = done;
      script.onerror = failed;
      document.head.append(script);
    }));

  // The window open now: its section's parts and the running effect.
  let open = null;
  const close = async () => {
    if (!open) return;
    const { fx, canvas, note, img, button } = open;
    open = null;
    button.textContent = "Try it live";
    button.setAttribute("aria-pressed", "false");
    canvas.remove();
    note.remove();
    img.style.display = "";
    await fx?.destroy();
  };
  // A clip started by hear.js ends the live window.
  document.addEventListener("play", () => close(), true);

  for (const section of document.querySelectorAll("section.fx")) {
    const name = section.id;
    const img = section.querySelector(":scope > img");
    const set = settings[name];
    if (!img || !set) continue;
    const button = document.createElement("button");
    button.type = "button";
    button.className = "try";
    button.textContent = "Try it live";
    button.setAttribute("aria-pressed", "false");
    // The picture and its button in one cell of the section's grid.
    const cell = document.createElement("figure");
    cell.className = "picture";
    img.replaceWith(cell);
    cell.append(img, button);
    button.addEventListener("click", async () => {
      const was = open?.button;
      await close();
      if (was === button) return;
      // hear.js's clip playing, if any, stops as its own button would stop it.
      document.querySelector('.hear button[aria-pressed="true"]')?.click();
      const canvas = document.createElement("canvas");
      canvas.className = "live";
      const note = document.createElement("p");
      note.className = "try-note";
      const moved = set.moved.length ? ` In the clip ${set.moved.join(" and ")} move as it plays: move them yourself.` : "";
      note.textContent = `Moody’s own window and sound, in your browser. Drag a value sideways, with ⇧ for finer steps.${moved}`;
      // As wide as the picture was, which the page's columns decide.
      const fit = { clientWidth: img.getBoundingClientRect().width };
      img.style.display = "none";
      img.after(canvas);
      button.after(note);
      button.textContent = "Stop";
      button.setAttribute("aria-pressed", "true");
      const mine = { canvas, note, img, button, fx: null };
      open = mine;
      try {
        await load();
        const fx = await Moody.mount(canvas, { effect: name, wasm: live + "moody.wasm", worklet: live + "worklet.js", fit });
        if (open !== mine) return fx.destroy();
        mine.fx = fx;
        for (const [id, value] of set.set) fx.set(id, value);
        await fx.file(`../audio/${set.sound}.mp3`);
      } catch (e) {
        note.textContent = `This browser could not run it: ${e.message}`;
      }
    });
  }
})();
