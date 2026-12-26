const DEFAULT_SERVER = "127.0.0.1:3000";
const input = document.getElementById("server");
const status = document.getElementById("status");
const recentList = document.getElementById("recent");

let recent = [];
try {
  const stored = JSON.parse(localStorage.getItem("servers") || "[]");
  if (Array.isArray(stored)) recent = stored.filter((value) => typeof value === "string").slice(0, 5);
} catch {
  recent = [];
}
input.value = recent[0] || DEFAULT_SERVER;

function serverUrl(address) {
  const candidate = address.includes("://") ? address : `http://${address}`;
  const parsed = new URL(candidate);
  if (!["http:", "https:"].includes(parsed.protocol)) {
    throw new Error("Use an http:// or https:// server address.");
  }
  return parsed;
}

async function connect(address) {
  let url;
  try {
    url = serverUrl(address.trim());
  } catch (error) {
    status.textContent = error.message;
    return;
  }

  status.textContent = "Checking server...";
  try {
    const response = await fetch(new URL("/health", url), {
      signal: AbortSignal.timeout(5000),
    });
    if (!response.ok) throw new Error("server health check failed");
  } catch {
    status.textContent = `Could not reach ${url.host}. Check the address and server status.`;
    return;
  }

  const addressToSave = url.origin;
  recent = [addressToSave, ...recent.filter((entry) => entry !== addressToSave)].slice(0, 5);
  try {
    localStorage.setItem("servers", JSON.stringify(recent));
  } catch {
    status.textContent = "Could not save recent servers; opening the connection.";
  }
  location.href = url.href;
}

for (const address of recent) {
  const item = document.createElement("li");
  const button = document.createElement("button");
  button.type = "button";
  button.textContent = address;
  button.addEventListener("click", () => connect(address));
  item.append(button);
  recentList.append(item);
}

document.getElementById("connect").addEventListener("submit", (event) => {
  event.preventDefault();
  connect(input.value);
});

