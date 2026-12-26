const screen = document.getElementById("screen");
const input = document.getElementById("cmd");
const typed = document.getElementById("typed");
let socket;

function print(text, className = "") {
  const row = document.createElement("div");
  row.textContent = text;
  row.className = className;
  screen.append(row);
  screen.scrollTop = screen.scrollHeight;
}

async function request(path, body) {
  const response = await fetch(path, body === undefined ? undefined : {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify(body),
  });
  if (!response.ok) throw new Error(`request failed (${response.status})`);
  return response;
}

function leave() {
  if (socket) socket.close();
  socket = undefined;
}

function join(id) {
  if (!/^[1-9]\d*$/.test(id ?? "")) {
    print("usage: /join thread-id", "err");
    return;
  }
  leave();
  screen.replaceChildren();
  const protocol = location.protocol === "https:" ? "wss:" : "ws:";
  socket = new WebSocket(`${protocol}//${location.host}/ws/${id}`);
  socket.addEventListener("open", () => print(`*** connected to thread ${id} ***`, "sys"));
  socket.addEventListener("message", (event) => {
    try {
      const post = JSON.parse(event.data);
      print(`[${new Date(post.ts * 1000).toLocaleTimeString()}] <${post.author}> ${post.body}`);
    } catch {
      print("received an invalid message from the server", "err");
    }
  });
  socket.addEventListener("close", () => print("*** disconnected ***", "sys"));
}

const commands = {
  help: () => print("/register name password  /login name password  /logout  /threads  /new title  /join id  /leave  /disconnect  /clear", "sys"),
  register: async ([username, password]) => {
    await request("/api/register", { username, password });
    print("account created; use /login to sign in", "sys");
  },
  login: async ([username, password]) => {
    await request("/api/login", { username, password });
    print("signed in", "sys");
  },
  logout: async () => {
    await request("/api/logout", {});
    leave();
    print("signed out", "sys");
  },
  threads: async () => {
    const threads = await (await request("/api/threads")).json();
    if (threads.length === 0) print("no threads yet; try /new title", "sys");
    for (const thread of threads) print(`#${thread.id}  ${thread.title}`);
  },
  new: async (words) => {
    const title = words.join(" ").trim();
    if (!title) throw new Error("usage: /new title");
    await request("/api/threads", { title });
    print("thread created; use /threads to find it", "sys");
  },
  join: ([id]) => join(id),
  leave,
  disconnect: () => history.back(),
  clear: () => screen.replaceChildren(),
};

function updateTypedLine() {
  input.type = /^\/(login|register)\s+\S+\s/.test(input.value) ? "password" : "text";
  typed.textContent = input.type === "password" ? "*".repeat(input.value.length) : input.value;
}

input.addEventListener("input", updateTypedLine);
screen.addEventListener("click", () => input.focus());
document.getElementById("prompt").addEventListener("click", () => input.focus());

document.getElementById("prompt").addEventListener("submit", async (event) => {
  event.preventDefault();
  const line = input.value.trim();
  input.value = "";
  input.type = "text";
  typed.textContent = "";
  if (!line) return;

  if (!line.startsWith("/")) {
    if (socket?.readyState === WebSocket.OPEN) socket.send(line);
    else print("not in a thread; type /help", "err");
    return;
  }

  const [name, ...args] = line.slice(1).split(/\s+/);
  if (!Object.hasOwn(commands, name)) {
    print("unknown command", "err");
    return;
  }
  try {
    await commands[name](args);
  } catch (error) {
    print(error.message || "request failed", "err");
  }
  input.focus();
});

print("Hackforum is ready. Click the terminal and type /help.", "sys");

