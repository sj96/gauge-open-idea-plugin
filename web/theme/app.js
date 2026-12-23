// Draws nothing. The IDE does not tell a plugin's code whether its theme is light or dark,
// but a page of the plugin sees it: this one is in the window all the time (an overlay that
// lets every click through) and tells the plugin, at the start and at every change, so
// that the syntax colours given for the light and the dark scheme follow the IDE.
(() => {
  "use strict";
  const api = window.openidea;
  const tell = () => {
    const dark = api?.theme ? !!api.theme.dark : document.documentElement.dataset.theme === "dark";
    api?.postMessage(JSON.stringify({ op: "theme", theme: dark ? "dark" : "light" }));
  };
  api?.onThemeChange?.(() => tell());
  new MutationObserver(tell).observe(document.documentElement, { attributes: true, attributeFilter: ["data-theme"] });
  tell();
})();
