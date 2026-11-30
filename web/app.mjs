import { submissionPortal } from "./site-config.mjs";
import { inspectBotZip } from "./zip-check.mjs";

const board = [...document.querySelectorAll("#board .card")];
const faceNames = board.map((card) => card.getAttribute("aria-label"));
const streetButtons = [...document.querySelectorAll("[data-street]")];
const streetDetails = {
  flop: {
    cells: [1, 3, 5, 7],
    note: "Flop reveals the four edge centers. The first betting round follows.",
  },
  turn: {
    cells: [0, 1, 2, 3, 5, 6, 7, 8],
    note: "Turn reveals all four corners. The center stays face down.",
  },
  river: {
    cells: [0, 1, 2, 3, 4, 5, 6, 7, 8],
    note: "River reveals the center. The highlighted diagonal is one legal line.",
  },
};
for (const button of streetButtons) {
  button.addEventListener("click", () => {
    const street = button.dataset.street;
    const { cells, note } = streetDetails[street];
    for (const [index, card] of board.entries()) {
      const faceUp = cells.includes(index);
      card.classList.toggle("is-hidden", !faceUp);
      card.classList.toggle("is-line", street === "river" && [0, 4, 8].includes(index));
      card.setAttribute("aria-label", faceUp ? faceNames[index] : `Face-down card at cell ${index}`);
    }
    for (const option of streetButtons) {
      option.setAttribute("aria-pressed", String(option === button));
    }
    document.querySelector("#board-count").textContent = `${cells.length} / 9 revealed`;
    document.querySelector("#board-note").textContent = note;
  });
}

const languageButtons = [...document.querySelectorAll("[data-language]")];
const commands = document.querySelector("#commands");
const starterDownload = document.querySelector("#starter-download");
const copyStatus = document.querySelector("#copy-status");
const nativeNote = document.querySelector("#native-note");
const pythonCommands = commands.textContent;
const cppCommands = pythonCommands
  .replace("cargo build", "sh starters/cpp/build.sh\ncargo build")
  .replace("starters/python", "starters/cpp");

for (const button of languageButtons) {
  button.addEventListener("click", () => {
    const isCpp = button.dataset.language === "cpp";
    commands.textContent = isCpp ? cppCommands : pythonCommands;
    starterDownload.href = isCpp ? "./downloads/cpp-starter.zip" : "./downloads/python-starter.zip";
    starterDownload.textContent = isCpp ? "Download C++ starter source" : "Download Python starter";
    copyStatus.textContent = "";
    nativeNote.hidden = !isCpp;
    for (const option of languageButtons) {
      option.setAttribute("aria-pressed", String(option === button));
    }
  });
}
document.querySelector("#copy-command").addEventListener("click", async () => {
  try {
    await navigator.clipboard.writeText(commands.textContent);
    copyStatus.textContent = "Copied to clipboard.";
  } catch {
    const selection = window.getSelection();
    const range = document.createRange();
    range.selectNodeContents(commands);
    selection.removeAllRanges();
    selection.addRange(range);
    copyStatus.textContent = "Commands selected. Use your keyboard shortcut to copy.";
  }
});

if (submissionPortal.startsWith("https://")) {
  const portalLink = document.querySelector("#portal-link");
  const portalStatus = document.querySelector("#portal-status");
  try {
    const url = new URL(submissionPortal);
    if (url.protocol === "https:" && !url.username && !url.password) {
      portalLink.href = url.href;
      portalLink.hidden = false;
      portalStatus.hidden = true;
    }
  } catch {
    // An incomplete URL leaves the submission link closed.
  }
}

const input = document.querySelector("#zip-file");
const dropZone = document.querySelector("#drop-zone");
const zipResult = document.querySelector("#zip-result");
let currentCheck = 0;

async function checkFile(file) {
  if (!file) return;
  const check = ++currentCheck;
  zipResult.dataset.state = "";
  zipResult.textContent = `Checking ${file.name}…`;
  try {
    const result = await inspectBotZip(file);
    if (check !== currentCheck) return;
    zipResult.dataset.state = "ok";
    const entryLabel = result.entries === 1 ? "entry" : "entries";
    zipResult.textContent = `${file.name} passed the basic checks (${result.entries} ${entryLabel}). Practice with this ZIP before you submit.`;
  } catch (error) {
    if (check !== currentCheck) return;
    zipResult.dataset.state = "error";
    zipResult.textContent = error.message;
  }
}

input.addEventListener("change", () => {
  checkFile(input.files[0]);
  input.value = "";
});
dropZone.addEventListener("dragover", (event) => {
  if (!event.dataTransfer.types.includes("Files")) return;
  event.preventDefault();
  event.dataTransfer.dropEffect = "copy";
  dropZone.classList.add("is-dragging");
});
dropZone.addEventListener("dragleave", (event) => {
  if (!dropZone.contains(event.relatedTarget)) dropZone.classList.remove("is-dragging");
});
dropZone.addEventListener("drop", (event) => {
  event.preventDefault();
  dropZone.classList.remove("is-dragging");
  checkFile(event.dataTransfer.files[0]);
});
