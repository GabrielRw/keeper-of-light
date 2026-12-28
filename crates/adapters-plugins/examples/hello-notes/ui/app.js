// Hello Notes: everything goes through window.keeper (host API 1).
const text = document.getElementById("text");
const list = document.getElementById("notes");
const count = document.getElementById("count");

async function render() {
  const keys = await keeper.storage.keys("note/");
  list.replaceChildren();
  for (const key of keys.reverse()) {
    const note = await keeper.storage.get(key);
    const li = document.createElement("li");
    const p = document.createElement("div");
    p.textContent = note;
    const row = document.createElement("div");
    row.className = "row";
    const toJournal = document.createElement("button");
    toJournal.textContent = "Add to journal";
    toJournal.onclick = async () => {
      await keeper.journal.write(note);
      toJournal.textContent = "Added";
      toJournal.disabled = true;
    };
    const del = document.createElement("button");
    del.textContent = "Delete";
    del.onclick = async () => {
      await keeper.storage.delete(key);
      render();
    };
    row.append(toJournal, del);
    li.append(p, row);
    list.append(li);
  }
}

text.addEventListener("input", async () => {
  const words = await keeper.logic.run("count_words", text.value);
  count.textContent = `${words} ${words === "1" ? "word" : "words"}`;
});

document.getElementById("save").onclick = async () => {
  const note = text.value.trim();
  if (!note) return;
  await keeper.storage.set(`note/${Date.now()}`, note);
  text.value = "";
  count.textContent = "";
  render();
};

render().catch((e) => {
  count.textContent = e.message;
});
