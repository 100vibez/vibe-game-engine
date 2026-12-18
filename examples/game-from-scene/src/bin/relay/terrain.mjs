// Generate the rocky valley mesh for the manual's lighting study.
import {writeFileSync} from 'node:fs';
const mix=(a,b,t)=>a+(b-a)*t*t*(3-2*t);
function hash(x,y){
  let h=Math.imul(x,1597334677)^Math.imul(y,3812015801);
  h=Math.imul(h^(h>>>16),2246822519);
  return ((h^(h>>>13))>>>0)/4294967296;
}
function noise(x,z){
  const u=Math.floor(x),v=Math.floor(z);
  const line=j=>mix(hash(u,j),hash(u+1,j),x-u);
  return mix(line(v),line(v+1),z-v);
}
function height(x,z){
  let sum=0;
  for(let i=1;i<200;i*=2.12){
    const n=noise(x*i/13+2.3,z*i/10+1.91);
    sum+=(.5-Math.abs(n-.5))/i**.89;
  }
  const bank=Math.abs(x+1.3*Math.sin(z*.45));
  const slope=Math.max(0,bank-3.9+Math.max(0,-z-13)*.11);
  return Math.max(0,1.1-Math.hypot(x,z-5.45)*.55)*.88+Math.max(.25,slope)*(.02+sum*1.94)+sum*.86-.78+Math.max(0,-z-16)*sum*.41;
}
const size=600, stride=size+1, verts=stride**2, offset=verts*12;
const buf=Buffer.alloc(offset*2+size*size*24);
let at=offset*2;
for(let row=0;row<=size;row++){
  for(let col=0;col<=size;col++){
    const i=row*stride+col;
    const u=(col/size-.5)*2,v=row/size;
    const x=u*(18+60*u*u),z=17-24*v-72*v**3;
    const h=height(x,z);
    const dx=height(x-.04,z)-height(x+.04,z),dz=height(x,z-.04)-height(x,z+.04);
    const len=Math.hypot(dx,.08,dz);
    [x,h,z].forEach((value,k)=>buf.writeFloatLE(value,i*12+k*4));
    [dx,.08,dz].forEach((value,k)=>buf.writeFloatLE(value/len,offset+i*12+k*4));
    if(col<size && row<size)for(const id of [i,i+1,i+stride,i+1,i+stride+1,i+stride]){
      buf.writeUInt32LE(id,at); at+=4;
    }
  }
}
writeFileSync('ridge.bin',buf);
writeFileSync('ridge.gltf',JSON.stringify({
  asset:{version:'2.0'},scene:0,scenes:[{nodes:[0]}],nodes:[{mesh:0}],
  meshes:[{primitives:[{attributes:{POSITION:0,NORMAL:1},indices:2,material:0}]}],
  materials:[{pbrMetallicRoughness:{baseColorFactor:[.08,.105,.15,1],metallicFactor:.32,roughnessFactor:.48}}],
  buffers:[{uri:'ridge.bin',byteLength:buf.length}],
  bufferViews:[0,1,2].map(i=>({buffer:0,byteOffset:i*offset,byteLength:i===2?size*size*24:offset})),
  accessors:[{bufferView:0,componentType:5126,count:verts,type:'VEC3',min:[-78,-1,-79],max:[78,300,17]},
    {bufferView:1,componentType:5126,count:verts,type:'VEC3'},
    {bufferView:2,componentType:5125,count:size*size*6,type:'SCALAR'}]
}));
