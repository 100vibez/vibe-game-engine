import {matchesQuery,exactRoute, filterCatalog, versionPicker} from './navigation.js';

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
dialog.addEventListener('keydown', event => {
  if (event.target===input && event.key==='Enter') {
    event.preventDefault();
    hits.querySelector('a')?.click();
    return;
  }
  if (!['ArrowDown','ArrowUp'].includes(event.key)) return;
  if (event.target!==input && !hits.contains(event.target)) return;
  event.preventDefault();
  const links=[input,...hits.querySelectorAll('a')];
  const step=event.key==='ArrowDown'?1:-1;
  links[(links.indexOf(event.target)+step+links.length)%links.length].focus();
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
    const candidates = await Promise.all(results.slice(0,20).map(hit => hit.data()));
    // A long unknown word can otherwise match a single axis such as Z.
    const rows = historyToggle ? candidates : candidates.filter(row=>matchesQuery(row,query));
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
      if (!historyToggle) describeGuide(link,row);
      hits.append(link);
    }
  } catch {
    if (current === request) hits.textContent = 'Search unavailable. Browse the chapter list instead.';
  }
};

// A section link keeps the page title and a plain-text sample for context.
function describeGuide(link,row) {
  const title=row.meta.title;
  const best=row.sub_results?.find(hit=>hit.title && hit.title!==title && hit.url?.includes('#'));
  const section=row.meta.section;
  let excerpt=row.plain_excerpt;
  if (best && title.toLowerCase()!==input.value.trim().toLowerCase()) {
    excerpt=best.plain_excerpt || best.excerpt?.replace(/<\/?mark>/gi,'');
    link.href=best.url;
    link.textContent=title+' / '+best.title;
  }
  if (section) {
    const group=document.createElement('span');
    group.textContent=section;
    link.prepend(group);
  }
  if (excerpt) {
    const sample=document.createElement('small');
    // Decode indexed entities without parsing any literal tags from the sample.
    const decoded=document.createElement('textarea');
    decoded.innerHTML=excerpt.replaceAll('<','&lt;');
    sample.textContent=decoded.value;
    link.append(sample);
  }
}
