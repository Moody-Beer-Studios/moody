// Each effect's own window, live, where its picture is: Moody's code drawing it and running its
// sound in the browser (crates/moody-web, built into ../live by tools/web.sh --site). The
// picture is what shows until the window is drawn, and where the browser cannot draw it.
// Without and With play the clip's sound through the window live, as its switch would: the
// switch flips them, and they flip the switch. One sound at a time, with hear.js's other
// clips. Without ../live/moody.wasm the page stays as it was.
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

  // The window whose sound plays now.
  let playing = null;
  const silence = () => {
    const was = playing;
    playing = null;
    if (!was) return;
    was.fx?.stop();
    for (const b of was.buttons) {
      b.setAttribute("aria-pressed", "false");
      b.style.setProperty("--at", 0);
    }
    if (!was.near) was.unmount();
  };
  // A clip of hear.js's ends the live sound.
  document.addEventListener("play", silence, true);

  const windows = [];
  for (const section of document.querySelectorAll("section.fx")) {
    const name = section.id;
    const img = section.querySelector(":scope > img");
    const set = settings[name];
    if (!img || !set) continue;
    // An effect with no clips (a meter, the tuner) gets one button, to hear what it shows.
    let box = section.querySelector(".hear");
    if (!box) {
      box = document.createElement("div");
      box.className = "hear";
      box.innerHTML = '<div class="sides"><button type="button" aria-pressed="false">Play</button></div>';
      const text = section.querySelector(":scope > div");
      text.insertBefore(box, text.querySelector(":scope > details"));
    }
    const buttons = [...box.querySelectorAll(".sides button")];
    if (buttons.length < 1 || buttons.length > 2) continue;
    // The picture and the window over it in one cell of the section's grid.
    const cell = document.createElement("figure");
    cell.className = "picture";
    img.replaceWith(cell);
    cell.append(img);
    // With one button, it is With; the switch then only switches.
    const [without, withIt] = buttons.length === 2 ? buttons : [null, buttons[0]];
    const win = { name, cell, img, buttons, fx: null, canvas: null, near: false, mounting: null };

    win.mount = () =>
      (win.mounting ??= (async () => {
        await load();
        const canvas = document.createElement("canvas");
        canvas.className = "live";
        canvas.setAttribute("aria-label", img.alt);
        cell.append(canvas);
        const fx = await Moody.mount(canvas, {
          effect: name,
          wasm: live + "moody.wasm",
          worklet: live + "worklet.js",
          owner: set.track,
          // Its size is the picture's, so that nothing moves when it takes the picture's place.
          height: +img.getAttribute("height"),
          fit: { clientWidth: img.getBoundingClientRect().width },
          drawn: () => cell.classList.add("drawn"),
          onbypass: (bypassed) => playing === win && without && press(bypassed ? without : withIt),
        });
        for (const [id, value] of set.set) fx.set(id, value);
        win.fx = fx;
        win.canvas = canvas;
        // Scrolled away while it was being made.
        if (!win.near && playing !== win) win.unmount();
        return fx;
      })());

    win.unmount = async () => {
      const making = win.mounting;
      if (!making) return;
      win.mounting = null;
      const fx = await making.catch(() => null);
      cell.classList.remove("drawn");
      win.canvas?.remove();
      win.fx = win.canvas = null;
      await fx?.destroy();
    };

    // Which of the two is pressed says whether the effect works.
    const press = (button) => {
      for (const b of buttons) b.setAttribute("aria-pressed", String(b === button));
    };

    const tick = () => {
      if (playing !== win || !win.fx) return;
      const { fx } = win;
      const at = fx.length ? fx.time / fx.length : 0;
      for (const b of buttons) b.style.setProperty("--at", b.getAttribute("aria-pressed") === "true" ? at : 0);
      // The values the clip moves, where they stand now: each point a jump.
      for (const [id, points] of set.moves) {
        const now = points.filter(([t]) => t <= fx.time).pop();
        if (now) fx.set(id, now[1]);
      }
      requestAnimationFrame(tick);
    };

    // Before hear.js's own answer: these two play live.
    box.addEventListener(
      "click",
      async (e) => {
        const button = e.target.closest("button");
        if (!buttons.includes(button)) return;
        e.stopPropagation();
        // With one button the switch stays as it is.
        const on = without ? button === withIt : null;
        if (playing === win && button.getAttribute("aria-pressed") === "true") return silence();
        if (playing === win) {
          // Over to the other side, from the same place.
          win.fx.bypass(!on);
          press(button);
          return;
        }
        silence();
        document.querySelector('.hear button[aria-pressed="true"]')?.click();
        playing = win;
        press(button);
        try {
          const fx = await win.mount();
          if (playing !== win) return;
          if (on !== null) fx.bypass(!on);
          if (fx.length) {
            await fx.play();
            fx.restart();
          } else {
            await fx.file(`../audio/${set.sound}.mp3`);
          }
          requestAnimationFrame(tick);
        } catch (err) {
          silence();
          console.error(err);
        }
      },
      true,
    );
    windows.push(win);
  }

  // A window is drawn while it is near the screen; the browser keeps only so many.
  const seen = new IntersectionObserver(
    (entries) => {
      for (const entry of entries) {
        const win = windows.find((w) => w.cell === entry.target);
        win.near = entry.isIntersecting;
        if (win.near) win.mount().catch((err) => console.error(err));
        else if (playing !== win) win.unmount();
      }
    },
    { rootMargin: "200px 0px" },
  );
  for (const win of windows) seen.observe(win.cell);
})();
