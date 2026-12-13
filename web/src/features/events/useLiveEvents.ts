import { useCallback, useEffect, useRef, useState } from 'react';
import { useQueryClient } from '@tanstack/react-query';

export function useLiveEvents(enabled: boolean) {
  const queryClient = useQueryClient();
  const [pendingNewCount, setPendingNewCount] = useState(0);
  const lastAdminRefresh = useRef(0);

  const clearPendingNew = useCallback(() => {
    setPendingNewCount(0);
  }, []);

  useEffect(() => {
    if (!enabled || typeof EventSource === 'undefined') return;
    const es = new EventSource('/api/v1/events');

    const handleEvent = (ev: MessageEvent) => {
      try {
        const data = JSON.parse(ev.data) as { type?: string };
        if (data.type === 'photo_upserted' || data.type === 'photo_deleted') {
          setPendingNewCount((c) => c + 1);
          const now = Date.now();
          if (now - lastAdminRefresh.current > 5000) {
            lastAdminRefresh.current = now;
            void queryClient.invalidateQueries({ queryKey: ['admin-status'] });
          }
        } else if (data.type === 'curation_updated') {
          void queryClient.invalidateQueries({ queryKey: ['facets'] });
          void queryClient.invalidateQueries({ queryKey: ['admin-status'] });
        } else if (data.type === 'settings_updated') {
          void queryClient.invalidateQueries({ queryKey: ['admin-status'] });
        }
      } catch {
        // ignore malformed event payload
      }
    };

    es.addEventListener('lrcgallery', handleEvent);
    return () => {
      es.removeEventListener('lrcgallery', handleEvent);
      es.close();
    };
  }, [enabled, queryClient]);

  return { pendingNewCount, clearPendingNew };
}
