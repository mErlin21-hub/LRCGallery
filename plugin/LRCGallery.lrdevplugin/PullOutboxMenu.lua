local LrTasks = import 'LrTasks'
local OutboxPuller = require 'OutboxPuller'

LrTasks.startAsyncTask(function()
    OutboxPuller.runForAllServices({ dryRun = false, silent = false, autoOnly = false })
end)
