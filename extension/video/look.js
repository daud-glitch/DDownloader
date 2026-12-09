// How the download button over videos looks (a part of video.js): its icon, its texts' English
// (when the browser has none), its style sheet and its markup.
(() => {
  const parts = (globalThis.__ddmVideoParts = globalThis.__ddmVideoParts || {});
  const LOGO = "data:image/png;base64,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";
  const FALLBACK = {
    video_download: "Download video",
    video_more: "More options",
    video_hide_here: "Hide on this video",
    video_close: "Close",
    video_settings: "Button settings...",
    video_sent: "Sent to DDownloader",
    video_failed: "DDownloader isn't installed or didn't start",
    video_off: "The download button is off on this site",
    video_drm: "Protected video: it can't be saved",
    video_drm_audio: "Protected audio: it can't be saved",
    video_protected: "Protected",
    video_download_audio: "Download audio",
    video_unnamed: "Open the video's own page and try there",
    video_open_post: "Open the post, then use the button there",
    video_drag: "Drag to move it along the video's edge",
    video_looking: "Looking up the qualities…",
    video_open_mdm: "Open in DDownloader…",
    video_no_choices: "No video to download here",
    video_playlist: "A list of videos: choose them in DDownloader",
    video_no_ytdlp: "DDownloader is getting ready for videos. Try again in a moment.",
    video_too_long: "Looking up took too long",
    video_busy: "DDownloader is busy with other videos",
    video_queued: "Added to the queue",
    video_failed_lookup: "Could not look it up",
    video_tab_video: "Video",
    video_tab_audio: "Audio",
    video_audio_original: "Audio only, original $1",
    video_audio_only: "Audio only $1",
    video_audio_original_short: "Original $1",
    video_pick_waiting: "Starting as soon as DDownloader is ready…",
    video_pick_gone: "That quality isn't available: choose another",
    video_whole_list: "Whole playlist…",
  };
  const CSS = `
:host { all: initial; }
* { box-sizing: border-box; }
/* A light, glossy panel that stands out over a dark video, with our icon: the classic download
   button's feel, made modern (rounded, crisp type, soft shadow and motion). */
.pill {
  display: flex; align-items: stretch; height: 34px; border-radius: 9px;
  background: linear-gradient(#ffffff, #f1f4f8 48%, #e3e8ef 52%, #eef2f6);
  color: #17324d; border: 1px solid rgba(23, 50, 77, .28);
  box-shadow: 0 4px 14px rgba(0, 0, 0, .32), 0 1px 0 rgba(255, 255, 255, .9) inset;
  font: 600 13px/1 "Segoe UI", system-ui, -apple-system, Roboto, sans-serif;
  opacity: 0; transform: translateY(-3px) scale(.98);
  transition: opacity .16s ease-out, transform .16s ease-out, filter .12s;
  user-select: none; -webkit-user-select: none; touch-action: none; white-space: nowrap;
}
.pill.shown { opacity: 1; transform: none; }
.pill.shown.resting { opacity: .5; }
.pill.dragging { cursor: grabbing; box-shadow: 0 10px 28px rgba(0, 0, 0, .45); transition: none; }
.pill.dragging .go { cursor: grabbing; }
/* Over copy-protected media: "Protected", amber, its click says why (#drm). */
.pill.drm { background: linear-gradient(#fffaf0, #f3e6c4); border-color: #a87b16; color: #5c4208; }
.pill.drm .go { cursor: help; }
.pill.ok { background: linear-gradient(#f2fff6, #d4f3df); border-color: #2f9a5b; color: #135c33; }
.pill.err { background: linear-gradient(#fff4f4, #f6d6d6); border-color: #c24848; color: #7d1f1f; }
button {
  /* all: unset resets box-sizing too, past the rule above: without it a menu item's 100 % width
     plus its padding ran past the menu's edge (#81). */
  all: unset; box-sizing: border-box; display: flex; align-items: center; gap: 8px;
  color: inherit; cursor: pointer; font: inherit;
}
.go { padding-block: 0; padding-inline: 8px 12px; border-start-start-radius: 8px; border-end-start-radius: 8px; cursor: grab; }
.more { padding: 0 9px; border-inline-start: 1px solid rgba(23, 50, 77, .18); }
.close { padding: 0 8px; border-inline-start: 1px solid rgba(23, 50, 77, .18); border-start-end-radius: 8px; border-end-end-radius: 8px; }
.go:hover, .more:hover { background: linear-gradient(rgba(214, 232, 255, .9), rgba(182, 212, 250, .9)); }
.close:hover { background: linear-gradient(rgba(255, 226, 226, .95), rgba(246, 196, 196, .95)); color: #9b1c1c; }
.go:active, .more:active { background: rgba(160, 196, 242, .9); }
.close:active { background: rgba(240, 170, 170, .95); }
.close svg { width: 10px; height: 10px; color: inherit; }
button:focus-visible { outline: 2px solid #2a78d6; outline-offset: -2px; }
.go img { width: 22px; height: 22px; flex: none; filter: drop-shadow(0 1px 1px rgba(0, 0, 0, .25)); }
.more svg { width: 12px; height: 12px; color: #3b5876; }
.compact .label { display: none; }
.compact .go { padding: 0 6px; border-start-start-radius: 8px; border-end-start-radius: 8px; }
.menu {
  position: absolute; min-width: 210px; padding: 4px; border-radius: 9px;
  background: #fbfcfe; color: #17324d; border: 1px solid rgba(23, 50, 77, .22);
  box-shadow: 0 12px 32px rgba(0, 0, 0, .35);
  font: 400 13px/1.2 "Segoe UI", system-ui, -apple-system, Roboto, sans-serif;
  display: none;
}
.menu.open { display: block; }
.menu button { display: block; width: 100%; padding: 8px 12px; border-radius: 6px; cursor: default; }
.menu button:hover, .menu button:focus-visible { background: #dceafb; outline: none; }
.menu hr { border: 0; border-top: 1px solid rgba(23, 50, 77, .12); margin: 4px 2px; }
/* The qualities: a row each (the app's name for it, its size at the end), a message while it
   looks or when it found none, "Open in…" last. Scrolls when there are many. */
.picks { min-width: 240px; max-width: 360px; max-height: min(300px, 45vh); overflow: auto; overscroll-behavior: contain; }
.picks:focus { outline: none; }
.menu .pick { display: flex; align-items: baseline; gap: 16px; }
.pick .name { overflow-wrap: anywhere; }
.pick .size { margin-inline-start: auto; color: #4a6681; font-variant-numeric: tabular-nums; white-space: nowrap; }
/* Video / Audio tabs over the rows, when the video has both. */
.tabs { display: flex; gap: 4px; padding: 0 0 4px; }
.tabs[hidden] { display: none; }
.menu .tab { flex: 1 1 0; width: auto; text-align: center; font-weight: 600; color: #3b5876; border-radius: 6px 6px 0 0; border-bottom: 2px solid transparent; }
.menu .tab[aria-selected="true"] { color: #17324d; border-bottom-color: #2a78d6; }
.note { padding: 8px 12px; color: #3b5876; overflow-wrap: anywhere; }
.note .why { display: block; margin-top: 4px; font-size: 12px; color: #5a7086; }
/* The page's own qualities while the app looks: a thin line moving along the menu's top edge (it
   stays there while the rows scroll) says the list is being checked; a row picked meanwhile pulses
   until the app's list comes and it is sent. */
.picks.refining {
  background: linear-gradient(90deg, rgba(42, 120, 214, 0), rgba(42, 120, 214, .7), rgba(42, 120, 214, 0)) -40% 1px / 40% 2px no-repeat, #fbfcfe;
  animation: ddm-refine 1.1s linear infinite; }
@keyframes ddm-refine { from { background-position: -40% 1px, 0 0; } to { background-position: 140% 1px, 0 0; } }
.menu .pick.waiting { background: #dceafb; animation: ddm-wait 1s ease-in-out infinite alternate; }
@keyframes ddm-wait { from { background: #dceafb; } to { background: #b9d5f6; } }
.live { position: absolute; width: 1px; height: 1px; overflow: hidden; clip-path: inset(50%); white-space: nowrap; }
@media (prefers-reduced-motion: reduce) { .pill { transition: none; transform: none; } .picks.refining, .menu .pick.waiting { animation: none; } .picks.refining { background-position: 50% 1px, 0 0; } }
`;
  const MARKUP = `
<div class="pill" part="pill">
  <button class="go" type="button">
    <img alt="" draggable="false">
    <span class="label"></span>
  </button>
  <button class="more" type="button" aria-haspopup="menu" aria-expanded="false">
    <svg viewBox="0 0 12 12" fill="none" stroke="currentColor" stroke-width="1.6"
      stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M3 4.5 6 7.5l3-3"/></svg>
  </button>
  <button class="close" type="button">
    <svg viewBox="0 0 10 10" fill="none" stroke="currentColor" stroke-width="1.6"
      stroke-linecap="round" aria-hidden="true"><path d="M2 2l6 6M8 2 2 8"/></svg>
  </button>
</div>
<div class="menu" role="menu">
  <button role="menuitem" data-act="download"></button>
  <hr>
  <button role="menuitem" data-act="hide"></button>
  <button role="menuitem" data-act="never"></button>
  <hr>
  <button role="menuitem" data-act="settings"></button>
</div>
<div class="menu picks" role="group" tabindex="-1" aria-describedby="said">
  <div class="note" id="said" role="status"></div>
  <div class="tabs" role="tablist" hidden>
    <button type="button" class="tab" role="tab" id="tab-video" aria-controls="qualities" data-tab="video"></button>
    <button type="button" class="tab" role="tab" id="tab-audio" aria-controls="qualities" data-tab="audio"></button>
  </div>
  <div class="qualities" id="qualities" role="none">
    <div class="rows" role="menu"></div>
  </div>
  <hr>
  <button data-act="list" hidden></button>
  <button data-act="window"></button>
  <div class="live" role="status" aria-live="polite"></div>
</div>`;
  parts.look = { LOGO, FALLBACK, CSS, MARKUP };
})();
