local LrDate = import 'LrDate'
local LrTasks = import 'LrTasks'

-- Global reload/shutdown guard so stale background tasks exit cleanly on plugin reload.
local session_id = tostring(LrDate.currentTime()) .. '-' .. tostring(math.random(100000, 999999))
_G.LRCGALLERY_SESSION_ID = session_id
if _G.LRCGALLERY_PAUSED == nil then
    _G.LRCGALLERY_PAUSED = false
end
_G.LRCGALLERY_APPLIED_META = _G.LRCGALLERY_APPLIED_META or {}

-- Optional background outbox poller: ONLY writes if BOTH server kill switch AND plugin autoBackSync are ON.
LrTasks.startAsyncTask(function()
    local OutboxPuller = require 'OutboxPuller'
    while _G.LRCGALLERY_SESSION_ID == session_id do
        LrTasks.sleep(60)
        if _G.LRCGALLERY_SESSION_ID ~= session_id then
            break
        end
        LrTasks.pcall(function()
            OutboxPuller.runForAllServices({ dryRun = false, silent = true, autoOnly = true })
        end)
    end
end)
