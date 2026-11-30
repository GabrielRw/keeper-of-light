// Runs before React to avoid a light flash in dark mode. External file (not inline) to keep script-src 'self'.
(function () {
  try {
    var t = localStorage.getItem("personal-ai.theme") || "system";
    var dark = t === "dark" || (t === "system" && matchMedia("(prefers-color-scheme: dark)").matches);
    if (dark) document.documentElement.classList.add("dark");
  } catch (e) {}
})();
