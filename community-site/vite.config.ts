import { defineConfig } from 'vite';
import react from '@vitejs/plugin-react';

// base './' keeps the build relocatable (GitHub Pages subpath, any static host).
export default defineConfig({
  base: './',
  plugins: [react()],
});
