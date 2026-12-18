import {execFileSync} from 'node:child_process';
execFileSync('python3',['scripts/requirements_index.py'],{cwd:'../..',stdio:'inherit'});
import fs from 'node:fs';
import {build} from 'astro';
import * as pagefind from 'pagefind';
const {pages,tasks,version,revision,base}=await import('./corpus.mjs');

const output='../../target/docs-site/';
const editor='../../crates/vibe-editor/';
await build({vite:{build:{emptyOutDir:true}},logLevel:'warn'});
for (const group of ['manual','handbook']) {
  const dir=output+group+'/';
  const docs=pages.filter(p=>p.group===group);
  for (const p of docs.filter(p=>p.path.endsWith('index.html')))
    fs.renameSync(dir+p.path.replace(/index.html$/, '__index.html'),dir+p.path);
  const write=(file,data)=>fs.writeFileSync(dir+file,typeof data==='string'?data:JSON.stringify(data,null,2)+'\n');
  for(const asset of ['site.js','site.css','navigation.js']) fs.copyFileSync(asset,dir+asset);
  for(const name of ['Inter-Regular.ttf','Inter-SemiBold.ttf','Inter-OFL.txt'])
    fs.copyFileSync(editor+'assets/fonts/'+name,dir+name);
  if(group==='manual'){
    fs.cpSync('visuals',dir+'visuals',{recursive:true});
    for(const asset of ['manual.css','reader.css','manual.js'])
      fs.copyFileSync(asset,dir+asset);
    for(const shot of ['viewport_move_gizmo','project_browser_new_project','top_bar_play_mode',
                       'assets_pane','inspector_entity','file_menu'])
      fs.copyFileSync(editor+'tests/snapshots/'+shot+'.png',dir+'visuals/'+shot+'.png');
    write('tasks.json',tasks.map(t=>({...t,revision,version,url:base+'/manual/tasks/'+t.id+'.md',
      cwd:'repository root',prerequisites:base+'/manual/getting-started/quick-start.md',
      verification:'Instructions only. No run result attached.'})));
  }
  write('routes.json',docs.map(({id,path,title,source,origin})=>({id,path,title,source:origin||source,version,revision})));
  const index=['# Vibe '+group+' · '+version,'','> Revision '+revision,''];
  for(const p of docs){
    const raw=p.path.replace(/\.html$/,'.md');
    write(raw,p.md.replace(/(\]\()(?!https?:)([^)]+)\.html(?=[#)])/g,'$1$2.md'));
    if(!p.history) index.push('- ['+p.title+']('+base+'/'+group+'/'+raw+')');
  }
  write('llms.txt',index.join('\n')+'\n');
  const {index:search}=await pagefind.createIndex();
  if(group==='handbook'){
    write('history.json',docs.filter(p=>p.history).map(({title,path,md})=>({title,path,md})));
  }
  const current=docs.filter(p=>!p.history);
  for(const p of current) {
    const result=await search.addHTMLFile({
      sourcePath:p.path,content:fs.readFileSync(dir+p.path,'utf8')
    });
    if(result.errors.length) throw Error(result.errors.join('\n'));
  }
  const saved=await search.writeFiles({outputPath:dir+'pagefind'});
  if(saved.errors.length) throw Error(saved.errors.join('\n'));
  console.log(group,docs.length,'pages,',current.length,'searchable');
  await search.deleteIndex();
}
await pagefind.close();
