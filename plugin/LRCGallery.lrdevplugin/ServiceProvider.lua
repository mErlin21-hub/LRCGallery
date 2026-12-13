local LrBinding = import 'LrBinding'
local LrDialogs = import 'LrDialogs'
local LrFileUtils = import 'LrFileUtils'
local LrProgressScope = import 'LrProgressScope'
local LrTasks = import 'LrTasks'
local LrView = import 'LrView'

local ApiClient = require 'ApiClient'
local MetadataHelper = require 'MetadataHelper'

local bind = LrView.bind

local function resolve_long_edge(props)
    local preset = props.resolutionPreset or '3840'
    if preset == 'original' then
        return nil
    elseif preset == 'custom' then
        local val = tonumber(props.customLongEdge) or 3840
        return math.max(480, math.min(16384, math.floor(val)))
    else
        return tonumber(preset) or 3840
    end
end

local ServiceProvider = {
    supportsIncrementalPublish = 'only',
    small_icon = nil,
    canExportVideo = false,

    -- Hide built-in LrC sections controlled directly by our presets
    hideSections = { 'exportLocation', 'fileNaming', 'fileSettings', 'imageSettings', 'outputSharpening', 'metadata', 'watermarking' },

    exportPresetFields = {
        { key = 'serverUrl', default = 'http://your-nas-ip:8090' },
        { key = 'syncToken', default = '' },
        { key = 'resolutionPreset', default = '3840' },
        { key = 'customLongEdge', default = 3840 },
        { key = 'jpegQuality', default = 84 },
        { key = 'colorSpace', default = 'sRGB' },
        { key = 'batchSize', default = 50 },
        { key = 'uploadConcurrency', default = 3 },
        { key = 'newestFirst', default = true },
        { key = 'stripGps', default = false },
        -- Safe Bi-Directional Back-Sync (all OFF / conservative by default)
        { key = 'enableBackSync', default = false },
        { key = 'backSyncRatings', default = true },
        { key = 'backSyncFlags', default = false },
        { key = 'backSyncFamilyFavorites', default = true },
        { key = 'autoBackSync', default = false },
    },

    sectionsForTopOfDialog = function(f, propertyTable)
        return {
            {
                title = 'LRCGallery Server Connection',
                synopsis = bind 'serverUrl',
                f:row {
                    f:static_text {
                        title = 'Server URL:',
                        width = LrView.share 'label_width',
                    },
                    f:edit_field {
                        value = bind 'serverUrl',
                        width_in_chars = 36,
                        immediate = true,
                    },
                },
                f:row {
                    f:static_text {
                        title = 'Sync Token:',
                        width = LrView.share 'label_width',
                    },
                    f:password_field {
                        value = bind 'syncToken',
                        width_in_chars = 36,
                        immediate = true,
                    },
                },
                f:row {
                    f:static_text {
                        title = '',
                        width = LrView.share 'label_width',
                    },
                    f:push_button {
                        title = 'Test Connection',
                        action = function()
                            LrTasks.startAsyncTask(function()
                                local ok, res = ApiClient.health(propertyTable.serverUrl, propertyTable.syncToken)
                                if ok and type(res) == 'table' then
                                    LrDialogs.message(
                                        'LRCGallery Connected',
                                        string.format(
                                            'Server v%s reachable (%s photos indexed).',
                                            tostring(res.version or '?'),
                                            tostring(res.total_photos or 0)
                                        ),
                                        'info'
                                    )
                                else
                                    LrDialogs.message(
                                        'LRCGallery Connection Failed',
                                        string.format(
                                            'URL: %s\nError: %s',
                                            tostring(propertyTable.serverUrl or '(empty)'),
                                            tostring(res or 'Unknown error')
                                        ),
                                        'critical'
                                    )
                                end
                            end)
                        end,
                    },
                },
            },
            {
                title = 'Export Resolution & Quality',
                synopsis = bind 'resolutionPreset',
                f:row {
                    f:static_text {
                        title = 'Long Edge:',
                        width = LrView.share 'label_width',
                    },
                    f:popup_menu {
                        value = bind 'resolutionPreset',
                        items = {
                            { title = '2048 px (Web Fast)', value = '2048' },
                            { title = '2560 px (Retina / Balanced)', value = '2560' },
                            { title = '3840 px (4K TV & Crisp Export)', value = '3840' },
                            { title = 'Original (Full Resolution)', value = 'original' },
                            { title = 'Custom Long Edge...', value = 'custom' },
                        },
                    },
                },
                f:row {
                    f:static_text {
                        title = 'Custom Pixels:',
                        width = LrView.share 'label_width',
                    },
                    f:edit_field {
                        value = bind 'customLongEdge',
                        enabled = LrBinding.keyEquals('resolutionPreset', 'custom'),
                        width_in_chars = 8,
                        min = 480,
                        max = 16384,
                        precision = 0,
                    },
                },
                f:row {
                    f:static_text {
                        title = 'JPEG Quality:',
                        width = LrView.share 'label_width',
                    },
                    f:slider {
                        value = bind 'jpegQuality',
                        min = 60,
                        max = 100,
                        integral = true,
                        width = 180,
                    },
                    f:static_text {
                        title = bind {
                            key = 'jpegQuality',
                            transform = function(v) return tostring(math.floor(v or 84)) .. '%' end,
                        },
                        width_in_chars = 5,
                    },
                },
                f:row {
                    f:static_text {
                        title = 'Color Space:',
                        width = LrView.share 'label_width',
                    },
                    f:popup_menu {
                        value = bind 'colorSpace',
                        items = {
                            { title = 'sRGB (Universal Web / TV)', value = 'sRGB' },
                            { title = 'Display P3 (Wide Gamut Apple)', value = 'DisplayP3' },
                        },
                    },
                },
                f:row {
                    f:static_text {
                        title = 'Privacy:',
                        width = LrView.share 'label_width',
                    },
                    f:checkbox {
                        title = 'Strip GPS coordinates on publish',
                        value = bind 'stripGps',
                    },
                },
            },
            {
                title = 'Sync & Backfill Settings',
                f:row {
                    f:static_text {
                        title = 'Chunk Batch Size:',
                        width = LrView.share 'label_width',
                    },
                    f:edit_field {
                        value = bind 'batchSize',
                        width_in_chars = 6,
                        min = 10,
                        max = 500,
                        precision = 0,
                    },
                    f:static_text {
                        title = 'photos per yield cycle',
                    },
                },
                f:row {
                    f:static_text {
                        title = 'Order:',
                        width = LrView.share 'label_width',
                    },
                    f:checkbox {
                        title = 'Prioritize newest capture dates first',
                        value = bind 'newestFirst',
                    },
                },
            },
            {
                title = 'Bi-Directional Back-Sync (Safe / Off by Default)',
                f:row {
                    f:static_text {
                        title = 'Master Switch:',
                        width = LrView.share 'label_width',
                    },
                    f:checkbox {
                        title = 'Allow pulling ratings & favorites back into this catalog',
                        value = bind 'enableBackSync',
                    },
                },
                f:row {
                    f:static_text {
                        title = '',
                        width = LrView.share 'label_width',
                    },
                    f:static_text {
                        title = 'Never deletes photos, moves files, or alters Develop edits. Server kill switch must also be ON.',
                    },
                },
                f:row {
                    f:static_text {
                        title = 'Allowed Fields:',
                        width = LrView.share 'label_width',
                    },
                    f:checkbox {
                        title = 'Star Ratings & Color Labels (Owner)',
                        value = bind 'backSyncRatings',
                        enabled = bind 'enableBackSync',
                    },
                },
                f:row {
                    f:static_text {
                        title = '',
                        width = LrView.share 'label_width',
                    },
                    f:checkbox {
                        title = 'Pick / Reject Flags (Owner)',
                        value = bind 'backSyncFlags',
                        enabled = bind 'enableBackSync',
                    },
                },
                f:row {
                    f:static_text {
                        title = '',
                        width = LrView.share 'label_width',
                    },
                    f:checkbox {
                        title = 'Family Favorites -> "LRCGallery — Family Favorites" collection',
                        value = bind 'backSyncFamilyFavorites',
                        enabled = bind 'enableBackSync',
                    },
                },
                f:row {
                    f:static_text {
                        title = 'Background:',
                        width = LrView.share 'label_width',
                    },
                    f:checkbox {
                        title = 'Auto-pull every 60s when Lightroom is open (otherwise manual menu pull only)',
                        value = bind 'autoBackSync',
                        enabled = bind 'enableBackSync',
                    },
                },
            },
        }
    end,

    updateExportSettings = function(exportSettings)
        exportSettings.LR_format = 'JPEG'
        exportSettings.LR_jpeg_quality = math.max(0.6, math.min(1.0, (exportSettings.jpegQuality or 84) / 100.0))
        exportSettings.LR_export_colorSpace = (exportSettings.colorSpace == 'DisplayP3') and 'DisplayP3' or 'sRGB'
        exportSettings.LR_includeVideoFiles = false
        exportSettings.LR_removeLocationMetadata = exportSettings.stripGps == true
        exportSettings.LR_metadata_keywordOptions = 'lightroomHierarchical'
        exportSettings.LR_embeddedMetadataOption = 'all'

        local longEdge = resolve_long_edge(exportSettings)
        if longEdge then
            exportSettings.LR_size_doConstrain = true
            exportSettings.LR_size_resizeType = 'longEdge'
            exportSettings.LR_size_units = 'pixels'
            exportSettings.LR_size_maxWidth = longEdge
            exportSettings.LR_size_maxHeight = longEdge
            exportSettings.LR_size_doNotEnlarge = true
        else
            exportSettings.LR_size_doConstrain = false
        end
    end,

    getCollectionBehaviorInfo = function(publishSettings)
        return {
            defaultCollectionName = 'Full Library',
            defaultCollectionCanBeDeleted = false,
            canAddCollection = true,
            maxCollectionSetDepth = 2,
        }
    end,

    processRenderedPhotos = function(functionContext, exportContext)
        local exportSession = exportContext.exportSession
        local exportSettings = exportContext.propertyTable
        local serverUrl = exportSettings.serverUrl
        local syncToken = exportSettings.syncToken
        local max_concurrency = math.max(1, math.min(4, math.floor(tonumber(exportSettings.uploadConcurrency) or 3)))
        local sessionGuard = _G.LRCGALLERY_SESSION_ID

        if _G.LRCGALLERY_PAUSED == true then
            LrDialogs.showBezel('LRCGallery Sync is Paused (resume from Library menu)', 3.0)
            return
        end

        local nPhotos = exportSession:countRenditions()
        local progressScope = exportContext:configureProgress {
            title = nPhotos > 1
                and string.format('Rendering %d photos for LRCGallery', nPhotos)
                or 'Rendering photo for LRCGallery',
        }
        local uploadScope = LrProgressScope {
            title = nPhotos > 1
                and string.format('Uploading %d photos to LRCGallery', nPhotos)
                or 'Uploading photo to LRCGallery',
        }
        uploadScope:setCancelable(true)

        local in_flight = 0
        local completed = 0
        local clean_base_url = tostring(serverUrl):gsub('/+$', '')

        local function is_stopped()
            return progressScope:isCanceled()
                or uploadScope:isCanceled()
                or _G.LRCGALLERY_PAUSED == true
                or _G.LRCGALLERY_SESSION_ID ~= sessionGuard
        end

        for _, rendition in exportContext:renditions { stopIfCanceled = true } do
            while in_flight >= max_concurrency and not is_stopped() do
                LrTasks.sleep(0.05)
            end

            if is_stopped() then
                break
            end

            local success, pathOrMessage = rendition:waitForRender()
            if success then
                local r = rendition
                local p = pathOrMessage
                local meta = MetadataHelper.buildIngestMetadata(r.photo, exportSettings)
                in_flight = in_flight + 1

                LrTasks.startAsyncTask(function()
                    local task_ok, task_err = LrTasks.pcall(function()
                        local ok, res = ApiClient.uploadPhoto(serverUrl, syncToken, meta.lrc_uuid, meta, p)
                        if LrFileUtils.exists(p) then
                            LrFileUtils.delete(p)
                        end

                        if ok and type(res) == 'table' then
                            r:recordPublishedPhotoId(meta.lrc_uuid)
                            r:recordPublishedPhotoUrl(clean_base_url .. '/?photo=' .. tostring(res.id or ''))
                        else
                            r:uploadFailed(tostring(res or 'upload failed'))
                        end
                    end)
                    if not task_ok then
                        if LrFileUtils.exists(p) then
                            LrFileUtils.delete(p)
                        end
                        r:uploadFailed(tostring(task_err or 'upload task failed'))
                    end
                    completed = completed + 1
                    in_flight = in_flight - 1
                    uploadScope:setPortionComplete(completed, nPhotos)
                    uploadScope:setCaption(string.format('Uploaded %d / %d photos', completed, nPhotos))
                end)
            else
                rendition:uploadFailed(tostring(pathOrMessage or 'render failed'))
                completed = completed + 1
                uploadScope:setPortionComplete(completed, nPhotos)
                uploadScope:setCaption(string.format('Uploaded %d / %d photos', completed, nPhotos))
            end
        end

        while in_flight > 0 do
            LrTasks.sleep(0.1)
        end
        uploadScope:done()
    end,

    deletePhotosFromPublishedCollection = function(publishSettings, arrayOfPhotoIds, deletedCallback, localCollectionId)
        local serverUrl = publishSettings.serverUrl
        local syncToken = publishSettings.syncToken
        local chunk = {}

        for i, remoteId in ipairs(arrayOfPhotoIds) do
            chunk[#chunk + 1] = tostring(remoteId)
            if #chunk >= 200 or i == #arrayOfPhotoIds then
                local ok, err = ApiClient.deletePhotos(serverUrl, syncToken, chunk)
                if ok then
                    for _, id in ipairs(chunk) do
                        deletedCallback(id)
                    end
                else
                    LrDialogs.message('LRCGallery Delete Failed', tostring(err), 'warning')
                end
                chunk = {}
            end
        end
    end,
}

return ServiceProvider
