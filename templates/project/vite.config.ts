import inertia from '@inertiajs/vite';
import tailwindcss from '@tailwindcss/vite';
import react from '@vitejs/plugin-react';
import laravel from 'laravel-vite-plugin';
import { defineConfig } from 'vite';

export default defineConfig({
    plugins: [
        laravel({ input: 'app/app.tsx', refresh: ['app/**'] }),
        inertia(),
        react(),
        tailwindcss(),
    ],
    server: { host: 'localhost' },
});
