/// <reference types="vite/client" />

import { createInertiaApp } from '@inertiajs/react';
import type { ComponentType } from 'react';
import './styles/app.css';

void createInertiaApp({
    resolve: async (name) => {
        const pages = import.meta.glob<{ default: ComponentType }>('./pages/**/*.tsx');
        const page = pages[`./pages/${name}.tsx`];
        if (!page) throw new Error(`Page not found: ${name}`);
        return (await page()).default;
    },
});
