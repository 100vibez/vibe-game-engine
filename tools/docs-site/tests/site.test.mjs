import test from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import {execFileSync} from 'node:child_process';
import {pages,revision,tasks} from '../corpus.mjs';
import {render} from '../render.mjs';

const read = file => fs.readFileSync('../../target/docs-site/'+file,'utf8');
test('crawl HTML links, images and fragments below the version root',()=>{
  execFileSync('python3',['-B','-c',[
    "import sys; sys.path.insert(0,'scripts')",
    'from check_book import errors, REPO',
    "issues=list(errors(REPO/'target/docs-site','/'))",
    "if issues: sys.exit('\\n'.join(issues))"
  ].join('\n')],{cwd:'../..',stdio:'inherit'});
});

for(const group of ['manual','handbook']) {
  test(group+' publishes matching routes, raw files and a separate search index',()=>{
    const docs=pages.filter(p=>p.group===group);
    const routes=JSON.parse(read(group+'/routes.json'));
    assert.equal(new Set(routes.map(r=>r.id)).size,docs.length);
    assert.equal(new Set(routes.map(r=>r.path)).size,docs.length);
    const index=JSON.parse(read(group+'/pagefind/pagefind-entry.json'));
    assert.equal(index.languages.en.page_count,docs.filter(p=>!p.history).length);
    const feed=read(group+'/llms.txt');
    assert.ok(feed.includes(revision));
    for (const p of docs) {
      const raw=p.path.replace(/\.html$/,'.md');
      const html=read(group+'/'+p.path);
      const md=read(group+'/'+raw);
      assert.ok(html.includes('/blob/'+revision+'/'),p.path);
      assert.ok(html.includes('href="#content"'),p.path);
      assert.equal(feed.includes('/'+group+'/'+raw+')'),!p.history,p.path);
      if(group==='manual') {
        assert.doesNotMatch(html+md,/REQ-|ADR-|devlog\/|handbook\/|AGENTS\.md/);
      }
    }
  });
}

test('manual exports task arguments, side effects and a real source',()=>{
  const rows=JSON.parse(read('manual/tasks.json'));
  assert.equal(rows.length,tasks.length);
  for(const row of rows) {
    assert.ok(fs.existsSync('../../'+row.source));
    assert.ok(row.effects.length && row.expected && row.verification);
    assert.ok(read('manual/tasks/'+row.id+'.md').includes(row.argv.join(' ')));
    assert.equal(row.revision,revision);
  }
  for(const file of ['llms.txt','tasks.json','routes.json','site.js','site.css'])
    assert.doesNotMatch(read('manual/'+file),/REQ-|ADR-|devlog\/|handbook\/|AGENTS\.md/);
});

test('article markup cannot run scripts or inject event handlers',()=>{
  const {html}=render('<script>alert(1)</script>\n\n[link](javascript:alert)\n\n<img onerror="x">');
  assert.doesNotMatch(html,/<script|href="javascript:|<img/i);
});

import {exactRoute,destination} from '../navigation.js';

test('version lookup follows a renamed guide and reports missing pages',()=>{
  const routes=[{id:'sample',path:'new.html'}];
  assert.equal(destination(routes,'sample'),'new.html');
  assert.equal(destination(routes,'absent'),null);
});

test('record lookup is exact and archive content stays in the handbook',()=>{
  const rows=JSON.parse(read('handbook/routes.json'));
  assert.equal(exactRoute(rows,'req-editor-262').path,'requirements/editor/REQ-EDITOR-262.html');
  assert.match(exactRoute(rows,'ADR-0120').path,/decisions\/ADR-0120-/);
  assert.equal(exactRoute(rows,'REQ-EDITOR-26'),undefined);
  assert.ok(JSON.parse(read('handbook/history.json')).length);
  assert.equal(fs.existsSync('../../target/docs-site/manual/history.json'),false);
});

test('the manual packages both sides of each interactive comparison',()=>{
  const home=read('manual/index.html');
  assert.match(home,/data-bloom/);
  assert.match(home,/visuals\/relay.png/);
  assert.match(home,/visuals\/unlit.png/);
  assert.match(home,/type="range"/);
  for (const [guide,frames] of [
    ['materials',['brass0','brass1','brass2','brass3']],
    ['light-units',['ev13','sun','ev15']]
  ]) {
    const html=read('manual/rendering/'+guide+'.html');
    assert.deepEqual([...html.matchAll(/data-study="([^"]+)"/g)].map(m=>m[1]),frames);
    for(const frame of [...frames,'relay','off'])
      assert.ok(fs.existsSync('../../target/docs-site/manual/visuals/'+frame+'.png'),frame);
  }
  assert.equal(read('manual/editor/overview.html').match(/data-info=/g).length,4);
  assert.ok(!fs.existsSync('../../target/docs-site/handbook/visuals'));
});

test('manual code highlights Rust and displays embedded markup literally',()=>{
  const {html}=render('```rust,ignore\nlet tag = "<script>";\n```',true);
  assert.match(html,/class="token keyword">let/);
  assert.match(html,/&lt;script&gt;/);
  assert.doesNotMatch(html,/<script>/);
  const unknown=render('```unknown" onclick="bad\n<img onerror="bad">\n```',true);
  assert.match(unknown.html,/<code class="language-text">&lt;img/);
  assert.doesNotMatch(unknown.html,/onclick|<img/);
});

test('manual Rust snippets preserve attributes and omit hidden doctest lines',()=>{
  const {html}=render('```rust,no_run\n# fn hidden() {}\n#[derive(Clone)]\nstruct Hero;\n```',true);
  assert.doesNotMatch(html,/hidden/);
  assert.match(html,/derive/);
  assert.match(html,/Hero/);
  const guide=read('manual/getting-started/a-small-2d-game.html');
  assert.ok(guide.indexOf('meadow.png')>0);
  assert.ok(guide.indexOf('mid-jump.png')>guide.indexOf('id="try-a-platformer"'));
  assert.match(guide,/<table tabindex="0">/);
});

import {matchesQuery} from '../navigation.js';
test('manual search rejects a one-letter fallback for a long unknown term',()=>{
  const page={meta:{title:'Sprite'},content:'Depth along Z and shadow.'};
  assert.ok(matchesQuery(page,'sprites shadows'));
  assert.ok(matchesQuery(page,'Z'));
  assert.ok(!matchesQuery(page,'zznotarealwordzz'));
});
