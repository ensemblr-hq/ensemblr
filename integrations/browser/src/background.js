// Send to Concierge: one background script for Firefox and Chromium.
// It reads only what the context-menu event carries and hands it to the
// native messaging host. No content scripts, no page access.

const api = globalThis.browser ?? globalThis.chrome;

const HOST = "dev.soldunov.concierge";
const BADGE_MS = 4000;

const MENUS = [
  { id: "page", contexts: ["page"], title: "Send page to Concierge" },
  { id: "link", contexts: ["link"], title: "Send link to Concierge" },
  { id: "image", contexts: ["image"], title: "Send image to Concierge" },
  { id: "selection", contexts: ["selection"], title: "Send selection to Concierge" },
];

// Drop undefined and empty values so the host never sees a null-ish field.
function compact(message) {
  return Object.fromEntries(
    Object.entries(message).filter(([, value]) => value !== undefined && value !== null && value !== ""),
  );
}

// Strings only: the host decides what to do with schemes like file: or data:.
// tab.title needs activeTab, which a context-menu click grants; info.pageUrl
// still names the page, as it does in frames.
function messageFor(info, tab) {
  switch (info.menuItemId) {
    case "page":
      return compact({ kind: "page", url: info.pageUrl ?? tab?.url, title: tab?.title });
    case "link":
      return compact({ kind: "link", url: info.linkUrl, title: info.linkText });
    case "image":
      return compact({ kind: "image", url: info.srcUrl, title: tab?.title });
    case "selection":
      return compact({ kind: "selection", text: info.selectionText, url: info.pageUrl ?? tab?.url, title: tab?.title });
    default:
      return null;
  }
}

// No notifications permission, so a failure shows as a short "!" on the toolbar button.
function flagFailure(tab) {
  const tabId = tab?.id;
  if (tabId === undefined || !api.action) {
    return;
  }
  api.action.setBadgeText({ text: "!", tabId });
  setTimeout(() => api.action.setBadgeText({ text: "", tabId }), BADGE_MS);
}

async function send(message, tab) {
  try {
    const reply = await api.runtime.sendNativeMessage(HOST, message);
    if (reply?.ok !== true) {
      console.error("Concierge host refused the message:", reply?.error ?? reply);
      flagFailure(tab);
    }
  } catch (error) {
    // Typically "Specified native messaging host not found": the host is not installed.
    console.error("Concierge host unreachable:", error);
    flagFailure(tab);
  }
}

// removeAll first, so a reinstall or update never hits duplicate ids. Menus persist across
// browser restarts, so only onInstalled creates them; a second listener on onStartup would
// race removeAll against create.
async function createMenus() {
  await api.contextMenus.removeAll();
  for (const menu of MENUS) {
    api.contextMenus.create(menu);
  }
}

api.runtime.onInstalled.addListener(createMenus);

api.contextMenus.onClicked.addListener((info, tab) => {
  const message = messageFor(info, tab);
  if (message) {
    send(message, tab);
  }
});
