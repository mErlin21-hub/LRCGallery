local LrDialogs = import 'LrDialogs'

_G.LRCGALLERY_PAUSED = not (_G.LRCGALLERY_PAUSED == true)
if _G.LRCGALLERY_PAUSED then
    LrDialogs.showBezel('LRCGallery Sync Paused', 2.0)
else
    LrDialogs.showBezel('LRCGallery Sync Resumed', 2.0)
end
