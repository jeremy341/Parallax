document.addEventListener('submit', (event) => {
  const name = event.target.dataset?.unlinkName;
  if (name && !window.confirm(`Unlink ${name}? It will stop uploading. Your existing activity stays.`)) {
    event.preventDefault();
  }
});

(() => {
  const select = document.getElementById('timezone');
  if (!select) return;

  let zone;
  try {
    zone = Intl.DateTimeFormat().resolvedOptions().timeZone;
  } catch {
    return;
  }
  if (!zone || select.dataset.current !== 'UTC' || zone === 'UTC') return;

  const index = [...select.options].findIndex((option) => option.value === zone);
  if (index === -1) return;
  select.selectedIndex = index;
  document.getElementById('tzdetected').textContent = zone;
  document.getElementById('tznote').hidden = false;
})();
