const { invoke } = window.__TAURI__.core;

const modifyButton = document.getElementById("modifyWindow");
const fullscreenButton = document.getElementById("fullscreen");
const minimizeButton = document.getElementById("minimizeBtn");
const closeButton = document.getElementById("closeBtn");
const statusEl = document.getElementById("status");
const statusTextEl = document.getElementById("statusText");
const statusMetaEl = document.getElementById("statusMeta");

const tauriWindow = window.__TAURI__?.window;
const appWindow =
  tauriWindow && typeof tauriWindow.getCurrentWindow === "function"
    ? tauriWindow.getCurrentWindow()
    : null;

function parseOptionalInt(value) {
  const num = Number.parseInt(value, 10);
  return Number.isFinite(num) ? num : null;
}

function getWindowParams() {
  const width = Number.parseInt(document.getElementById("width").value, 10);
  const height = Number.parseInt(document.getElementById("height").value, 10);
  const x = parseOptionalInt(document.getElementById("x").value);
  const y = parseOptionalInt(document.getElementById("y").value);

  if (!Number.isFinite(width) || width <= 0) {
    throw new Error("Width must be a positive number");
  }
  if (!Number.isFinite(height) || height <= 0) {
    throw new Error("Height must be a positive number");
  }

  return { params: { width, height, x, y } };
}

function formatMeta(payload) {
  if (!payload || !payload.params) {
    return "Auto • screen size";
  }
  const { width, height, x, y } = payload.params;
  const pos =
    x == null && y == null
      ? "centered"
      : `x:${x == null ? "auto" : x} y:${y == null ? "auto" : y}`;
  return `${width}x${height} • ${pos}`;
}

function getErrorMessage(error) {
  if (typeof error === "string") {
    return error;
  }
  if (error && typeof error.message === "string") {
    return error.message;
  }
  try {
    return JSON.stringify(error);
  } catch {
    return String(error);
  }
}

function setStatus(state, text, meta) {
  statusEl.dataset.state = state || "idle";
  statusTextEl.textContent = text;
  statusMetaEl.textContent = meta || "";
  statusEl.title = meta ? `${text}: ${meta}` : text;
}

function setBusy(isBusy) {
  modifyButton.disabled = isBusy;
  fullscreenButton.disabled = isBusy;
  document.body.dataset.busy = isBusy ? "1" : "0";
}

async function modifyWindow(payload) {
  const meta = formatMeta(payload);
  setBusy(true);
  setStatus("pending", "Applying window changes", meta);

  try {
    await invoke("modify_warcraft_window", payload || undefined);
    setStatus("success", "Window updated", meta);
  } catch (error) {
    const message = getErrorMessage(error);
    console.error("Window update failed:", error);
    setStatus("error", "Failed to update window", message);
  } finally {
    setBusy(false);
  }
}

modifyButton.addEventListener("click", () => {
  try {
    const payload = getWindowParams();
    modifyWindow(payload);
  } catch (error) {
    const message = getErrorMessage(error);
    setStatus("error", "Invalid input", message);
  }
});

fullscreenButton.addEventListener("click", () => {
  modifyWindow();
});

if (appWindow) {
  if (minimizeButton) {
    minimizeButton.addEventListener("click", () => {
      appWindow.minimize();
    });
  }

  if (closeButton) {
    closeButton.addEventListener("click", () => {
      appWindow.close();
    });
  }
}

setStatus("idle", "Ready", "Idle");
