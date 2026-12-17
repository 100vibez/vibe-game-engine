import {exactRoute, filterCatalog, versionPicker} from './navigation.js';

const root = new URL('./',import.meta.url);
const filters = document.querySelector('#filters');
if (filters) filterCatalog(filters,document.querySelector('article'));
const versions = document.querySelector('#versions');
versionPicker(versions,root,versions.dataset.options.split(','));
const historyToggle = document.querySelector('#history');
if (historyToggle) historyToggle.onchange = () => input.oninput();
let records, archive;
async function load(file) {
  const response = await fetch(new URL(file, root));
  if (!response.ok) throw Error();
  return response.json();
}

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
    const extra = [];
    if (historyToggle && /^[a-z]+-/i.test(query)) {
      records ??= await load('routes.json');
      const match = exactRoute(records, query);
      if (match) extra.push({url:new URL(match.path,root).href,meta:{title:match.title}});
    }
    const index = await import('./pagefind/pagefind.js');
    const {results} = await index.search(query);
    const rows = await Promise.all(results.slice(0,20).map(hit => hit.data()));
    if (historyToggle?.checked) {
      archive ??= await load('history.json');
      const archived = archive.filter(row=>row.md.toLowerCase().includes(query.toLowerCase()));
      for (const row of archived.slice(0,10)) {
        rows.push({url:new URL(row.path,root).href,meta:{title:'Historical · '+row.title}});
      }
    }
    if (current !== request) return;
    if (!rows.length && !extra.length) hits.textContent = 'No matches';
    const seen = new Set();
    for (const row of [...extra,...rows]) {
      const url = new URL(row.url,location.href).href;
      if (seen.has(url)) continue;
      seen.add(url);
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
