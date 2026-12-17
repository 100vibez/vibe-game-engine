const menu = document.querySelector('#menu');
const nav = document.querySelector('nav');
menu.onclick = () => menu.setAttribute('aria-expanded', nav.classList.toggle('open'));
const search = document.querySelector('#search');
const dialog = document.querySelector('dialog');
const input = dialog.querySelector('input');
const hits = document.querySelector('#hits');
search.hidden = false;
search.onclick = () => dialog.showModal();
document.addEventListener('keydown', event => {
  if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === 'k') {
    event.preventDefault();
    search.click();
  }
});
let request = 0;
input.oninput = async () => {
  const current = ++request;
  const query = input.value.trim();
  hits.replaceChildren();
  if (!query) return;
  try {
    const index = await import('./pagefind/pagefind.js');
    const {results} = await index.search(query);
    const rows = await Promise.all(results.slice(0,20).map(hit => hit.data()));
    if (current !== request) return;
    if (!rows.length) hits.textContent = 'No matches';
    for (const row of rows) {
      const link = document.createElement('a');
      link.className = 'result';
      link.href = row.url;
      link.textContent = row.meta.title || row.url;
      hits.append(link);
    }
  } catch {
    if (current === request) hits.textContent = 'Search unavailable. Browse the chapter list instead.';
  }
};
