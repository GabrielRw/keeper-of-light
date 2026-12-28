// window.keeper: host API 1 for plugin pages (ADR 0018). Served by the app as
// kolplugin://<plugin id>/__keeper.js. Load it with
//   <script src="__keeper.js"></script>
// Every call goes to the app, which checks it against the permissions the
// owner granted. Calls resolve with the result or reject with an Error whose
// `code` is "not_permitted", "invalid" or "failed".
//
// It also gives the page the app's light or dark theme, whatever the Mac uses:
// as `color-scheme` on <html> (so the CSS colours Canvas and CanvasText follow)
// and as `data-theme`. Load it in <head>, before the page is drawn.
(() => {
  const setTheme = (theme) => {
    if (theme !== "light" && theme !== "dark") return;
    document.documentElement.style.colorScheme = theme;
    document.documentElement.dataset.theme = theme;
  };
  setTheme(new URLSearchParams(location.hash.slice(1)).get("theme"));
  let next = 1;
  const pending = new Map();
  window.addEventListener("message", (event) => {
    if (event.source !== window.parent) return;
    const m = event.data;
    if (!m || m.keeper !== 1) return;
    if (m.theme) setTheme(m.theme);
    if (!pending.has(m.id)) return;
    const { resolve, reject } = pending.get(m.id);
    pending.delete(m.id);
    const reply = m.reply || {};
    if ("error" in reply) {
      const err = new Error(reply.error);
      err.code = reply.code;
      reject(err);
    } else {
      resolve(reply.ok);
    }
  });
  const call = (op, args = {}) =>
    new Promise((resolve, reject) => {
      const id = next++;
      pending.set(id, { resolve, reject });
      window.parent.postMessage({ keeper: 1, id, call: { ...args, op } }, "*");
    });
  window.keeper = Object.freeze({
    api: 1,
    call,
    storage: Object.freeze({
      get: (key) => call("storage.get", { key }),
      set: (key, value) => call("storage.set", { key, value: String(value) }),
      delete: (key) => call("storage.delete", { key }),
      keys: (prefix = "") => call("storage.keys", { prefix }),
    }),
    journal: Object.freeze({
      // `question` (string) or `{ question, writtenAt }`; `writtenAt` (Unix ms)
      // puts a note written elsewhere on its own day.
      write: (text, options) => {
        const o = typeof options === "string" ? { question: options } : (options ?? {});
        return call("journal.write", {
          text,
          ...(o.question ? { question: o.question } : {}),
          ...(o.writtenAt != null ? { written_at: o.writtenAt } : {}),
        });
      },
    }),
    // Copies of notes kept in another app, for My Agent to read. `save` takes
    // up to 100 `{ path, title, text, author?, modified? }`; `author` is "user"
    // or "someone_else", and left out when unknown.
    notes: Object.freeze({
      save: (notes, missing = []) => call("notes.save", { notes, missing }),
      list: () => call("notes.list"),
      delete: (paths) => call("notes.delete", { paths }),
    }),
    model: Object.freeze({
      chat: (prompt, options = {}) => call("model.chat", { ...options, prompt }),
    }),
    logic: Object.freeze({
      run: (fn, input = "") => call("logic.run", { function: fn, input: String(input) }),
    }),
  });
})();
