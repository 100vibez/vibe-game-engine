import {Marked} from 'marked';
import Slugger from 'github-slugger';
import clean from 'sanitize-html';

import Prism from 'prismjs';
import 'prismjs/components/prism-rust.js';
import 'prismjs/components/prism-bash.js';
import 'prismjs/components/prism-json.js';
import 'prismjs/components/prism-toml.js';

function highlight({text,lang}) {
  const language=(lang||'').split(/[ ,]/)[0];
  if(language==='rust') {
    text=text.split('\n').filter(line=>!/^\s*#(?: |$)/.test(line))
      .map(line=>line.replace(/^(\s*)##/,'$1#')).join('\n');
  }
  const grammar=['rust','sh','bash','json','toml'].includes(language) && Prism.languages[language];
  const html=grammar?Prism.highlight(text,grammar,language):Prism.util.encode(text);
  return '<pre><code class="language-'+(grammar?language:'text')+'">'+html+'</code></pre>';
}

export function render(md,manual=false) {
  const slugger = new Slugger();
  const toc = [];
  const parser = new Marked({renderer:{
    ...(manual?{code:highlight}:{}),
    heading({tokens,depth}) {
      const html = this.parser.parseInline(tokens);
      const text = clean(html,{allowedTags:[]}).replaceAll('&amp;', '&').replaceAll('&gt;', '>').replaceAll('&lt;', '<');
      const id = slugger.slug(text);
      if (depth===2) toc.push({text,id});
      return `<h${depth} id="${id}">${html}</h${depth}>`;
    },
    html({text}) {
      return text.replaceAll('&','&amp;').replaceAll('<','&lt;');
    }
  }});
  const html = clean(parser.parse(md), {
    allowedAttributes:{...clean.defaults.allowedAttributes,
      '*':['id'],code:['class'],span:['class']},
    allowedSchemes:['https','http','mailto'],
    allowProtocolRelative:false
  });
  if(!manual) return {html,toc};
  const accessible=html.replaceAll('<table>', '<table tabindex="0">')
    .replaceAll('<pre>', '<pre tabindex="0">');
  return {html:accessible,toc};
}
