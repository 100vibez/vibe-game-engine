export function filterCatalog(form, article) {
  const [areas, statuses] = form.querySelectorAll('select');
  const sections = [...article.querySelectorAll('h2')].filter(h => h.nextElementSibling?.matches('table'));
  const allStatuses = new Set();
  for (const section of sections) {
    areas.add(new Option(section.textContent, section.id));
    for (const row of section.nextElementSibling.querySelectorAll('tbody tr')) {
      allStatuses.add(row.lastElementChild.textContent.trim());
    }
  }
  for (const status of [...allStatuses].sort()) statuses.add(new Option(status, status));
  function refresh() {
    let count = 0;
    for (const section of sections) {
      const table = section.nextElementSibling;
      const before = count;
      for (const row of table.querySelectorAll('tbody tr')) {
        const status = row.lastElementChild.textContent.trim();
        row.hidden = Boolean((areas.value && areas.value !== section.id) ||
          (statuses.value && statuses.value !== status));
        if (!row.hidden) count++;
      }
      section.hidden = table.hidden = count === before;
      const link = document.querySelector('aside a[href="#'+section.id+'"]');
      if (link) link.hidden = section.hidden;
    }
    form.querySelector('output').textContent = count + ' requirements';
  }
  form.onchange = refresh;
  form.querySelector('button').onclick = () => {
    areas.value = statuses.value = '';
    refresh();
  };
  form.hidden = false;
  refresh();
}

export function destination(routes, id) {
  return routes.find(row => row.id === id)?.path ?? null;
}

export function exactRoute(routes, query) {
  const key = query.trim().toUpperCase();
  return routes.find(row => row.id.toUpperCase() === key);
}

export function versionPicker(form, root, versions) {
  const select = form.elements.version;
  const output = form.querySelector('output');
  for (const version of versions) {
    if (version !== document.body.dataset.version) select.add(new Option(version, version));
  }
  if (select.length < 2) return;
  form.hidden = false;
  form.onsubmit = async event => {
    event.preventDefault();
    const group = root.pathname.split('/').at(-2);
    const target = new URL('../../'+select.value+'/'+group+'/', root);
    try {
      const response = await fetch(new URL('routes.json', target));
      if (!response.ok) throw Error();
      const path = destination(await response.json(), document.body.dataset.id);
      if (path) location.assign(new URL(path, target));
      else output.textContent = 'This page is unavailable in '+select.value+'.';
    } catch {
      output.textContent = 'Could not load the selected version.';
    }
  };
}

// Keep inflections such as "shadows" and "shadow" while rejecting one-letter fallbacks.
export function matchesQuery(row,query) {
  const words=query.toLowerCase().match(/[a-z0-9]{4,}/g) || [];
  const text=(row.meta.title+' '+row.content).toLowerCase();
  return words.every(word=>text.includes(word.slice(0,Math.max(4,word.length-2))));
}
