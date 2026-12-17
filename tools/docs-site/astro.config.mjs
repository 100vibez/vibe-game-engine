import {defineConfig} from 'astro/config';

export default defineConfig({
  outDir: '../../target/docs-site',
  build: {format: 'file'},
});
