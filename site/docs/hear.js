// The sounds on the effects and instruments pages. Without this file each is the browser's own
// player; with it, a button each, one sound at a time, and a comparison (data-ab) carries on
// from the same place when you go from one side to the other.
(() => {
  const all = [];
  let playing = null;
  const stop = () => {
    if (!playing) return;
    playing.audio.pause();
    playing.button.setAttribute("aria-pressed", "false");
    playing.button.style.setProperty("--at", 0);
    playing = null;
  };
  const tick = () => {
    if (!playing) return;
    const { audio, button } = playing;
    button.style.setProperty("--at", audio.duration ? audio.currentTime / audio.duration : 0);
    requestAnimationFrame(tick);
  };
  for (const box of document.querySelectorAll(".hear")) {
    const row = document.createElement("div");
    row.className = "sides";
    for (const audio of box.querySelectorAll("audio")) {
      const button = document.createElement("button");
      button.type = "button";
      button.textContent = audio.title;
      button.setAttribute("aria-pressed", "false");
      const side = { audio, button, box };
      all.push(side);
      audio.controls = false;
      audio.addEventListener("ended", () => playing === side && stop());
      button.addEventListener("click", () => {
        const was = playing;
        const at = was && was !== side && was.box === box && "ab" in box.dataset ? was.audio.currentTime : 0;
        stop();
        if (was === side) return;
        playing = side;
        button.setAttribute("aria-pressed", "true");
        audio.currentTime = at;
        audio.play().catch(() => playing === side && stop());
        requestAnimationFrame(tick);
      });
      row.append(button);
    }
    box.prepend(row);
    // The other side is fetched as soon as one is reached for, so that going over does not wait.
    if ("ab" in box.dataset) {
      row.addEventListener("pointerenter", () => box.querySelectorAll("audio").forEach((a) => (a.preload = "auto")), { once: true });
    }
  }
})();
