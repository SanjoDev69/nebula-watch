const api = globalThis.browser || globalThis.chrome;
const control = document.getElementById('enabled');
const status = document.getElementById('status');
api.storage.local.get({ enabled: false }).then(({ enabled }) => { control.checked = enabled; });
control.addEventListener('change', async () => {
  await api.storage.local.set({ enabled: control.checked });
  status.textContent = control.checked ? 'Browser collection enabled.' : 'Browser collection paused.';
});
