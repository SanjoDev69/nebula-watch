const HOST = 'org.nebulatrack.browser';
const ALARM = 'nebulatrack-active-page';

async function browserApi() {
  return globalThis.browser || globalThis.chrome;
}

async function sample() {
  const api = await browserApi();
  const { enabled } = await api.storage.local.get({ enabled: false });
  if (!enabled) return;
  const focused = await api.windows.getLastFocused();
  if (!focused || !focused.focused) return;
  const tabs = await api.tabs.query({ active: true, lastFocusedWindow: true });
  const tab = tabs[0];
  if (!tab || tab.incognito || !tab.url || !/^https?:\/\//i.test(tab.url)) return;
  try {
    const url = new URL(tab.url);
    if (url.hostname.toLowerCase().endsWith('.onion')) return;
    const now = Math.floor(Date.now() / 1000);
    const port = api.runtime.connectNative(HOST);
    port.postMessage({
      id: `${now}-${Math.random().toString(36).slice(2)}`,
      browser: /firefox/i.test(navigator.userAgent) ? 'Firefox' : 'Chromium',
      url: tab.url, title: (tab.title || '').slice(0, 512),
      start: now - 60, end: now, private: false
    });
    port.disconnect();
  } catch (error) {
    console.warn('NebulaTrack local sensor is not installed:', error);
  }
}

async function start() {
  const api = await browserApi();
  await api.alarms.create(ALARM, { periodInMinutes: 1 });
}

if (globalThis.browser) {
  browser.runtime.onInstalled.addListener(start);
  browser.runtime.onStartup.addListener(start);
  browser.alarms.onAlarm.addListener(alarm => { if (alarm.name === ALARM) sample(); });
} else {
  chrome.runtime.onInstalled.addListener(start);
  chrome.runtime.onStartup.addListener(start);
  chrome.alarms.onAlarm.addListener(alarm => { if (alarm.name === ALARM) sample(); });
}
