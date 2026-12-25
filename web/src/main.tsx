import { StrictMode } from 'react';
import { createRoot } from 'react-dom/client';
import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import App from './App';
import './index.css';

function syncStandaloneViewportClass() {
  const isStandalone =
    window.matchMedia('(display-mode: standalone)').matches ||
    (window.navigator as Navigator & { standalone?: boolean }).standalone === true;

  if (!isStandalone) {
    document.documentElement.classList.remove('ios-translucent-standalone');
    return;
  }

  const probe = document.createElement('div');
  probe.style.cssText =
    'position:fixed;inset:0;padding-top:env(safe-area-inset-top,0px);visibility:hidden;pointer-events:none;';
  document.documentElement.appendChild(probe);

  const safeTop = parseFloat(window.getComputedStyle(probe).paddingTop) || 0;
  const fixedHeight = probe.getBoundingClientRect().height;
  probe.remove();

  const screenHeight =
    window.innerWidth > window.innerHeight
      ? Math.min(window.screen.width, window.screen.height)
      : Math.max(window.screen.width, window.screen.height);

  const hasChinGapBug =
    safeTop > 0 &&
    fixedHeight > 0 &&
    screenHeight > fixedHeight &&
    Math.abs(screenHeight - (fixedHeight + safeTop)) <= 6;

  document.documentElement.classList.toggle('ios-translucent-standalone', hasChinGapBug);
}

syncStandaloneViewportClass();
window.addEventListener('resize', syncStandaloneViewportClass);
window.addEventListener('orientationchange', () => {
  window.setTimeout(syncStandaloneViewportClass, 150);
});

const queryClient = new QueryClient({
  defaultOptions: {
    queries: {
      staleTime: 30_000,
      gcTime: 15 * 60_000,
      refetchOnWindowFocus: false,
      retry: 1,
    },
  },
});

if ('serviceWorker' in navigator && import.meta.env.PROD) {
  window.addEventListener('load', () => {
    void navigator.serviceWorker.register('/sw.js').catch(() => {});
  });
}

createRoot(document.getElementById('root')!).render(
  <StrictMode>
    <QueryClientProvider client={queryClient}>
      <App />
    </QueryClientProvider>
  </StrictMode>
);
