local LrTasks = import 'LrTasks'
local OutboxPuller = require 'OutboxPuller'

LrTasks.startAsyncTask(function()
    OutboxPuller.runForAllServices({ dryRun = true, silent = false, autoOnly = false })
end)
