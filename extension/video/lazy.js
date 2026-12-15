// Defer the video-button stack in empty child frames (ads, trackers). Top frame always
// runs (SPAs add <video> later). Loaded before the other video/* parts and video.js.
// page.js / media.js still run in every frame — download hand-off is unchanged.
(() => {
  const frameTop = (() => {
    try {
      return globalThis.top === globalThis.window;
    } catch {
      return false;
    }
  })();
  const mediaHere = () =>
    document.getElementsByTagName("video").length > 0 ||
    document.getElementsByTagName("audio").length > 0;

  if (frameTop || mediaHere()) {
    globalThis.__ddmVideoDefer = false;
    return;
  }

  globalThis.__ddmVideoDefer = true;
  let done = false;
  const ext = globalThis.browser ?? globalThis.chrome;
  const stop = () => {
    try {
      mo.disconnect();
    } catch {
      // Already disconnected.
    }
    removeEventListener("playing", onPlay, true);
    removeEventListener("loadedmetadata", onPlay, true);
    removeEventListener("ddm-media", onMedia, true);
  };
  const kick = () => {
    if (done) return;
    done = true;
    globalThis.__ddmVideoDefer = false;
    stop();
    const boot = globalThis.__ddmVideoBoot;
    if (typeof boot === "function") boot();
  };
  const onPlay = (e) => {
    if (e.isTrusted && e.target instanceof HTMLMediaElement) kick();
  };
  const onMedia = () => kick();
  const mo = new MutationObserver(() => {
    if (mediaHere()) kick();
  });
  try {
    if (document.documentElement) {
      mo.observe(document.documentElement, { childList: true, subtree: true });
    }
  } catch {
    // playing / ddm-media still kick.
  }
  addEventListener("playing", onPlay, { capture: true, passive: true });
  addEventListener("loadedmetadata", onPlay, { capture: true, passive: true });
  addEventListener("ddm-media", onMedia, true);
  globalThis.__mdmVideoButton = {
    alive: () => Boolean(ext.runtime?.id),
    teardown: () => {
      done = true;
      stop();
    },
  };
})();
