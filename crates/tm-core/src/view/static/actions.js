// The static view's review script (11.20; 11.15; CUJ 4). Loaded by every
// claim page as a file; no inline event handlers anywhere in the view.
//
// Each claim page carries a `tm-review` block with the export's
// `chain_head` and `exported_at` and the claim's ref and current revision.
// The ticks made on a page are kept in the browser's local storage under
// the chain head, so ticks made on several claim pages of one export add
// up, and the download button on any claim page offers one 11.15 action
// file, `actions.json`, holding every `claim.review` item ticked against
// that chain head. `tm apply` reads the file.
(function () {
  "use strict";
  var block = document.getElementById("tm-review");
  if (!block) { return; }
  var review;
  try { review = JSON.parse(block.textContent); } catch (e) { return; }
  var storeKey = "tm-actions:" + review.chain_head;

  function load() {
    try {
      var raw = window.localStorage.getItem(storeKey);
      var parsed = raw ? JSON.parse(raw) : null;
      return (parsed && typeof parsed === "object") ? parsed : {};
    } catch (e) { return {}; }
  }
  function save(items) {
    try { window.localStorage.setItem(storeKey, JSON.stringify(items)); } catch (e) { /* storage refused */ }
  }
  function actionFile(items) {
    var list = [];
    Object.keys(items).sort().forEach(function (ref) {
      var it = items[ref];
      var entry = { op: "claim.review", ref: ref, revision: it.revision, outcome: it.outcome };
      if (it.note) { entry.note = it.note; }
      list.push(entry);
    });
    return { actions: 1, exported_at: review.exported_at, chain_head: review.chain_head, items: list };
  }

  var form = document.querySelector("form.tm-review");
  if (!form) { return; }
  // Enter in the note field would submit the form as a GET and reload the
  // page with the note in its URL; every tick is saved as it is made.
  form.addEventListener("submit", function (e) { e.preventDefault(); });
  var radios = form.querySelectorAll("input[name=outcome]");
  var note = form.querySelector("input[name=note]");
  var count = document.getElementById("tm-count");
  var download = document.getElementById("tm-download");
  var clear = document.getElementById("tm-clear");

  function refresh() {
    var items = load();
    var mine = items[review.ref];
    for (var i = 0; i < radios.length; i++) {
      radios[i].checked = mine ? radios[i].value === mine.outcome : radios[i].value === "";
    }
    if (note && mine && !document.activeElement.isSameNode(note)) { note.value = mine.note || ""; }
    if (count) { count.textContent = String(Object.keys(items).length); }
  }
  function record() {
    var items = load();
    var outcome = "";
    for (var i = 0; i < radios.length; i++) { if (radios[i].checked) { outcome = radios[i].value; } }
    if (outcome === "") {
      delete items[review.ref];
    } else {
      items[review.ref] = { revision: review.revision, outcome: outcome, note: note ? note.value : "" };
    }
    save(items);
    refresh();
  }

  for (var i = 0; i < radios.length; i++) { radios[i].addEventListener("change", record); }
  if (note) { note.addEventListener("input", record); }
  if (download) {
    download.addEventListener("click", function () {
      var text = JSON.stringify(actionFile(load()), null, 2) + "\n";
      var blob = new Blob([text], { type: "application/json" });
      var url = URL.createObjectURL(blob);
      var a = document.createElement("a");
      a.href = url;
      a.download = "actions.json";
      document.body.appendChild(a);
      a.click();
      document.body.removeChild(a);
      setTimeout(function () { URL.revokeObjectURL(url); }, 1000);
    });
  }
  if (clear) {
    clear.addEventListener("click", function () {
      var n = Object.keys(load()).length;
      if (n > 0 && !window.confirm("Clear every tick made against this export (" + n + ")?")) { return; }
      save({});
      refresh();
    });
  }
  refresh();
})();
