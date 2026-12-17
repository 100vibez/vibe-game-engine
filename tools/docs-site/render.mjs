import {Marked} from 'marked';
import Slugger from 'github-slugger';
import clean from 'sanitize-html';

export function render(md) {
  const slugger = new Slugger();
  const toc = [];
  const parser = new Marked({renderer:{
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
      '*':['id'],code:['class']},
    allowedSchemes:['https','http','mailto'],
    allowProtocolRelative:false
  });
  return {html,toc};
}
