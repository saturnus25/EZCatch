const table = document.getElementById("evidence");
const status = document.getElementById("status");
const locale = document.documentElement.lang;
const english = locale === "en";
if (table) {
  const body = table.tBodies[0];
  const rows = Array.from(body.rows);
  const headers = Array.from(table.tHead.rows[0].cells);
  const filterBar = document.getElementById("filters");
  const query = document.getElementById("query");
  const confidence = document.getElementById("confidence");
  const category = document.getElementById("category");
  const collator = new Intl.Collator(locale, { numeric: true, sensitivity: "base" });
  const text = new Map(rows.map(row => [row, row.textContent.toLocaleLowerCase(locale)]));
  const hosted = location.protocol === "https:" &&
    location.hostname.endsWith(".ezcatch.invalid") &&
    typeof window.chrome?.webview?.postMessage === "function";

  function filter() {
    const term = query.value.trim().toLocaleLowerCase(locale);
    let visible = 0;
    for (const row of rows) {
      row.hidden = (confidence.value && row.dataset.confidence !== confidence.value) ||
        (category.value && !row.dataset.categories.split("|").includes(category.value)) ||
        !text.get(row).includes(term);
      if (!row.hidden) visible++;
    }
    status.textContent = english
      ? visible + " of " + rows.length + " findings visible"
      : visible + " de " + rows.length + " hallazgos visibles";
  }

  function sortBy(button) {
    const header = button.closest("th");
    const direction = header.getAttribute("aria-sort") === "ascending" ? "descending" : "ascending";
    for (const column of headers) column.removeAttribute("aria-sort");
    header.setAttribute("aria-sort", direction);
    const index = header.cellIndex;
    const factor = direction === "ascending" ? 1 : -1;
    const ordered = Array.from(body.rows).sort((left, right) => {
      const a = left.cells[index].dataset.value;
      const b = right.cells[index].dataset.value;
      return factor * (header.dataset.type === "number" ? Number(a) - Number(b) : collator.compare(a, b));
    });
    for (const row of ordered) {
      if (typeof body.moveBefore === "function") body.moveBefore(row, null);
      else body.append(row);
    }
    const ascending = direction === "ascending";
    status.textContent = english
      ? "Sorted by " + button.textContent.trim() + ", " + (ascending ? "ascending" : "descending") + "."
      : "Orden por " + button.textContent.trim() + ", " + (ascending ? "ascendente" : "descendente") + ".";
  }

  async function copy(target) {
    try {
      await navigator.clipboard.writeText(target.textContent);
      status.textContent = english ? "Path copied." : "Ruta copiada.";
    } catch {
      const selection = window.getSelection();
      const range = document.createRange();
      range.selectNodeContents(target);
      selection.removeAllRanges();
      selection.addRange(range);
      status.textContent = english ? "Path selected. Press Ctrl+C to copy." : "Ruta seleccionada. Pulsa Ctrl+C para copiarla.";
      target.scrollIntoView({ block: "nearest", inline: "nearest" });
    }
  }

  for (const header of headers.filter(column => column.dataset.type)) {
    const button = document.createElement("button");
    button.type = "button";
    button.textContent = header.textContent;
    button.setAttribute("commandfor", table.id);
    button.setAttribute("command", "--sort");
    const direction = document.createElement("span");
    direction.className = "direction";
    direction.setAttribute("aria-hidden", "true");
    button.append(direction);
    header.replaceChildren(button);
  }

  function runCommand(command, button, target) {
    if (command === "--sort" && target === table) sortBy(button);
    if (command === "--copy" && target?.matches("code.path")) void copy(target);
  }

  if ("commandForElement" in HTMLButtonElement.prototype) {
    document.addEventListener("command", event => runCommand(event.command, event.source, event.target), true);
  } else {
    table.addEventListener("click", event => {
      const button = event.target.closest("button[command]");
      if (button) runCommand(button.getAttribute("command"), button, document.getElementById(button.getAttribute("commandfor")));
    });
  }
  if (hosted) {
    table.addEventListener("click", event => {
      const button = event.target.closest("button[data-open]");
      if (button) window.chrome.webview.postMessage({ action: "open-location", id: button.dataset.open });
    });
    for (const button of table.querySelectorAll("button[data-open]")) button.hidden = false;
  }
  for (const actions of table.querySelectorAll(".actions")) actions.hidden = false;
  filterBar.addEventListener("input", filter);
  filterBar.hidden = false;
  filter();
}
