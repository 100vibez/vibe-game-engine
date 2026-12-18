// The studio is an independent consumer of the public API, outside the engine workspace.
import {execFileSync} from 'node:child_process';
import fs from 'node:fs';
import {resolve} from 'node:path';

const repo=resolve(import.meta.dirname,'../../..');
const cwd=resolve(repo,'target/manual-studio');
fs.mkdirSync(cwd,{recursive:true});
const run=(bin,args)=>execFileSync(bin,args,{cwd,stdio:'inherit'});
fs.copyFileSync(repo+'/Cargo.lock',cwd+'/Cargo.lock');
fs.writeFileSync(cwd+'/Cargo.toml',`[workspace]
[package]
name = "manual-studio"
version = "0.1.0"
edition = "2021"
publish = false

[dependencies]
vibe-engine = { path = "../../crates/vibe-engine" }
log = "0.4"

[[bin]]
name = "capture"
path = "studio.rs"

[[bin]]
name = "simple"
path = "simple.rs"

[profile.dev]
debug = false
`);
fs.copyFileSync(import.meta.dirname+'/studio.rs',cwd+'/studio.rs');
const example=fs.readFileSync(repo+'/examples/simple-scene/src/main.rs','utf8');
if (!example.includes('fn create_scene()')) throw Error('Review the example before capturing');
fs.writeFileSync(cwd+'/simple.rs',`use vibe_engine::prelude::*;
use vibe_engine::render::HeadlessRenderer;
fn main() -> Result<(), String> {
    let mut renderer=HeadlessRenderer::new(create_scene(),Default::default(),960,540)?;
    renderer.render(4)?.save("simple.png").map_err(|error| error.to_string())
}
${example.slice(example.indexOf('fn create_scene()'))}`);
const relay=repo+'/examples/game-from-scene/src/bin/relay';
fs.copyFileSync(relay+'/scene.rs',cwd+'/scene.rs');
run(process.execPath,[relay+'/terrain.mjs']);
run('cargo',['build','--bins']);
run('cargo',['run','--locked','--bin','simple']);
for (const name of ['relay','off','study','brass0','brass1','brass2','brass3','sun','unlit','ev13','ev15'])
  run('cargo',['run','--locked','--bin','capture','--',name]);
console.log('Review the PNG files in '+cwd);
