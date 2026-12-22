import {execFileSync} from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path/posix';

const root = '../..';
const git = (...args) => execFileSync('git', args, {cwd:root, encoding:'utf8'}).trim();
export const revision = git('rev-parse', 'HEAD');
export const version = process.env.DOCS_VERSION || 'next';
if (!/^(next|v?\d+\.\d+\.\d+(?:-[\w.-]+)?)$/.test(version)) throw Error('Invalid version');
export const versions = [...new Set([version,...(process.env.DOCS_VERSIONS || '').split(',').filter(Boolean)])];
if (versions.some(v=>! /^(next|v?\d+\.\d+\.\d+(?:-[\w.-]+)?)$/.test(v))) throw Error('Invalid versions');
export const repo = 'https://github.com/100vibez/vibe-game-engine';
export const base = (process.env.DOCS_URL || 'https://100vibez.github.io/vibe-game-engine') + '/' + version;
const read = file => fs.readFileSync(root+'/'+file,'utf8');
const internal = /\/(design|feature-matrix|ecs-features|scene-features)\.md$|^docs\/rendering\/(features|record(-[a-z0-9-]+)?)\.md$/;
const files = git('ls-files','*.md').split('\n');
const pages = [];
const byFile = new Map();
const route = file => file.replace(/^docs\//,'').replace(/README.md$/,'index.md').replace(/\.md$/,'.html');

function add(group, section, source, title, raw=read(source), url=route(source), id=url.slice(0,-5)) {
  const page = {group, section, source, title, raw, path:url, id, backlinks:new Set()};
  pages.push(page);
  byFile.set(source,page);
  return page;
}

const guideIds=JSON.parse(read('tools/docs-site/guide-ids.json'));
let section = 'Start here';
for (const line of read('docs/SUMMARY.in.md').split('\n')) {
  if (line.startsWith('# ') && line !== '# Summary') section=line.slice(2);
  const match=line.match(/\[(.+?)\]\((.+?\.md)\)/);
  if (!match) continue;
  const file='docs/'+match[2];
  if (!files.includes(file) || !/^docs\/(introduction\.md|(?:getting-started|editor|architecture|scenes|rendering|systems|reference|shipping)\/[^/]+\.md)$/.test(file))
    throw Error('Review manual input '+file);
  if (internal.test(file)) continue;
  if (!guideIds[file]) throw Error('Assign a stable guide ID to '+file);
  add('manual',section,file,match[1]).id=guideIds[file];
}

const home = add('manual','Start here','tools/docs-site/tasks.json','Build a game',
  '# Build a game with Vibe\n\nStart with a working example or open a project in the scene editor.\n\n','index.html','home');
const tasks=JSON.parse(read(home.source));
for (const task of tasks) {
  const md = '# '+task.title+'\n\n'+task.intent+'\n\n> '+task.effects.join(' ')+'\n\n'+
    'From the repository root with the [build prerequisites](../getting-started/quick-start.md) installed:\n\n' +
    '```sh\n'+task.argv.join(' ')+'\n```\n\n'+task.steps.map(([name,body])=>'## '+name+'\n\n'+body).join('\n\n')+
    '\n\n## Expected result\n\n'+task.expected+'\n\n[Inspect the source]('+repo+'/blob/'+revision+'/'+task.source+')\n';
  const file='docs/tasks/'+task.id+'.md';
  const page=add('manual','Try it',file,task.title,md,route(file),task.id);
  page.origin=home.source;
  home.raw+='## ['+task.title+']('+page.path.replace('.html','.md')+')\n\n'+task.intent+'\n\n';
}
home.raw+='\n[Explore the full manual](introduction.md)\n';
byFile.set('docs/index.md',home);

const handbook=add('handbook','Engineering','tools/docs-site/README.md','Engineering handbook',
  '# Engineering handbook\n\nFollow an engine change from its design through review and verification.\n\n','index.html','home');
const sources = files.filter(f=>internal.test(f)||/^(docs\/(requirements|decisions)\/|devlog\/|(?:AGENTS|CHANGELOG|CONTRIBUTING|GIT_WORKFLOW)\.md$)/.test(f));
sources.push('docs/requirements/catalog.md');
for(const file of new Set(sources)){
  const raw=read(file);
  const category=file.split('/')[1];
  const section=internal.test(file)?'Design':file.includes('/') && !category.endsWith('.md')?category:'Process';
  const title=raw.match(/^#\s+(.+)$/m)?.[1]||path.basename(file,'.md');
  const page=add('handbook',section,file,title,raw);
  page.history=['archive','measurements','research'].includes(section);
  page.record=/\/(?:REQ-|ADR-)/.test(file);
  if(page.record) page.id=path.basename(file,'.md').replace(/^(ADR-\d+)-.*$/, '$1');
}
for(const [heading,filter] of [
  ['Start here',p=>/^(devlog\/(architecture|process|releases|status)|docs\/requirements\/(README|catalog))/.test(p.source)],
  ['Design and delivery',p=>!p.history&&!p.record],
  ['Decisions',p=>p.section==='decisions'],
  ['Historical material',p=>p.history]
]){
  handbook.raw+='\n## '+heading+'\n\n';
  for(const p of pages.filter(p=>p.group==='handbook'&&p!==handbook&&filter(p)))
    handbook.raw+='- ['+p.title.replace(/[\[\]]/g,'')+']('+p.source+')\n';
}
handbook.history=false;

function destination(p,href) {
  if(/^(?:[a-z]+:|#|\/)/i.test(href)) return href.replace(repo+'/blob/develop/',repo+'/blob/'+revision+'/');
  const [name,anchor]=href.split('#');
  const start=p===home?'docs':p===handbook?'':path.dirname(p.source);
  const key=path.normalize(path.join(start,name)).replace(/\/$/,'');
  const other=byFile.get(key)||byFile.get(key+'/README.md');
  if(other && p!==handbook && !p.source.endsWith('catalog.md')) other.backlinks.add(p);
  const dest=other ? path.relative(path.dirname(p.group+'/'+p.path),other.group+'/'+other.path)
    : repo+'/'+(files.includes(key)||path.extname(key)?'blob':'tree')+'/'+revision+'/'+key;
  return dest+(anchor?'#'+anchor:'');
}

for(const page of pages){
  page.md=page.raw.replace(/(\]\()([^\s)]+)(\))/g,(_,a,href,b)=>a+destination(page,href)+b);
}
export {pages,tasks};

// A guide may cite a contract. Preserve that edge on the record, omit the
// parenthetical citation from the downloadable guide and the search input.
function publicText(line) {
  return line.replace(/\[(?:ADR-|REQ-)[^\]]+\]\([^)]+\)|\b(?:ADR-|REQ-)[A-Z0-9-]+/g,'⟐')
    .replace(/ \(⟐[^()]*\)/g,'')
    .replace(/[,;] ⟐(?=\))/g,'');
}
for (const p of pages.filter(p=>p.group==='manual')) {
  let code=false;
  p.md=p.md.split('\n').map(line=>{
    if(/^ *(?:```|~~~)/.test(line)) code=!code;
    return code?line:publicText(line);
  }).join('\n');
  if(/⟐|\/handbook\/|devlog\/|REQ-|ADR-/.test(p.md))
    throw Error(p.path + JSON.stringify(p.md.split('\n').filter(l=>/⟐|\/handbook\/|devlog\/|REQ-|ADR-/.test(l)).map(l=>l.slice(-145))));
}
