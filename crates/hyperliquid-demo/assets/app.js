const apiCalls = [
  {
    id: "spot-meta",
    title: "Spot Meta",
    description: "Spot tokens and universe coverage.",
  },
  {
    id: "spot-meta-and-asset-ctxs",
    title: "Spot Meta + Asset Ctx",
    description: "Metadata paired with asset context rows.",
  },
  {
    id: "perp-meta",
    title: "Perp Meta",
    description: "Perp universe and margin tiers.",
  },
  {
    id: "perp-meta-and-asset-ctxs",
    title: "Perp Meta + Asset Ctx",
    description: "Funding, impact prices, and premium data.",
  },
  {
    id: "perps-at-open-interest-cap",
    title: "Perps at OI Cap",
    description: "Perps capped by open interest.",
  },
  {
    id: "predicted-fundings",
    title: "Predicted Fundings",
    description: "Upcoming funding rates across venues.",
  },
];

const state = {
  mode: "mock",
  streamSource: null,
};

const apiGrid = document.getElementById("api-grid");
const runAllButton = document.getElementById("run-all");
const modeButtons = document.querySelectorAll(".mode-button");
const streamLog = document.getElementById("stream-log");
const streamStatus = document.getElementById("stream-status");
const streamConnect = document.getElementById("stream-connect");
const streamClear = document.getElementById("stream-clear");
const streamAutoScroll = document.getElementById("stream-autoscroll");

function setMode(mode) {
  state.mode = mode;
  modeButtons.forEach((button) => {
    button.classList.toggle("active", button.dataset.mode === mode);
  });
  runAllCalls();
  connectStream();
}

function formatTimestamp(date = new Date()) {
  return date.toLocaleTimeString([], { hour: "2-digit", minute: "2-digit", second: "2-digit" });
}

function renderApiCards() {
  apiGrid.innerHTML = "";
  apiCalls.forEach((call, index) => {
    const card = document.createElement("article");
    card.className = "api-card";
    card.style.animationDelay = `${0.05 * index}s`;

    const title = document.createElement("h3");
    title.textContent = call.title;

    const description = document.createElement("p");
    description.textContent = call.description;

    const meta = document.createElement("div");
    meta.className = "api-meta";
    meta.innerHTML = `<span class="endpoint">/${call.id}</span><span class="stamp">--</span>`;
    const stamp = meta.querySelector(".stamp");

    const output = document.createElement("pre");
    output.className = "api-output";
    output.textContent = "Click Run to fetch data.";

    const button = document.createElement("button");
    button.className = "ghost-button";
    button.textContent = "Run";
    button.addEventListener("click", () => runCall(call.id, output, stamp));

    card.append(title, description, meta, output, button);
    apiGrid.append(card);
  });
}

async function runCall(id, output, stamp) {
  output.textContent = "Loading...";
  const url = `/api/info/${id}?mode=${state.mode}`;
  try {
    const response = await fetch(url);
    if (!response.ok) {
      throw new Error(`HTTP ${response.status}`);
    }
    const payload = await response.json();
    output.textContent = JSON.stringify(payload.data, null, 2);
    stamp.textContent = formatTimestamp();
  } catch (error) {
    output.textContent = `Error: ${error.message}`;
    stamp.textContent = "--";
  }
}

function runAllCalls() {
  apiGrid.querySelectorAll(".api-card").forEach((card, index) => {
    const call = apiCalls[index];
    const output = card.querySelector(".api-output");
    const stamp = card.querySelector(".stamp");
    runCall(call.id, output, stamp);
  });
}

function setStreamStatus(text, isActive) {
  streamStatus.textContent = text;
  streamStatus.classList.toggle("active", isActive);
}

function appendStreamLine(payload) {
  const line = document.createElement("div");
  line.className = "stream-line";
  const header = document.createElement("strong");
  header.textContent = `${formatTimestamp()} · ${payload.channel || "stream"}`;
  const body = document.createElement("div");
  body.textContent = JSON.stringify(payload, null, 2);
  line.append(header, body);
  streamLog.append(line);

  if (streamAutoScroll.checked) {
    streamLog.scrollTop = streamLog.scrollHeight;
  }
}

function clearStream() {
  streamLog.innerHTML = "";
}

function connectStream() {
  if (state.streamSource) {
    state.streamSource.close();
  }

  clearStream();
  setStreamStatus("Connecting...", false);
  const url = `/api/stream?mode=${state.mode}&coin=BTC&channel=trades`;
  const source = new EventSource(url);
  state.streamSource = source;

  source.onopen = () => {
    setStreamStatus(`Connected (${state.mode})`, true);
  };

  source.onmessage = (event) => {
    try {
      const payload = JSON.parse(event.data);
      appendStreamLine(payload);
    } catch (error) {
      appendStreamLine({ error: "invalid json", raw: event.data });
    }
  };

  source.onerror = () => {
    setStreamStatus("Disconnected", false);
  };
}

modeButtons.forEach((button) => {
  button.addEventListener("click", () => setMode(button.dataset.mode));
});

runAllButton.addEventListener("click", runAllCalls);
streamConnect.addEventListener("click", connectStream);
streamClear.addEventListener("click", clearStream);

renderApiCards();
setMode("mock");
